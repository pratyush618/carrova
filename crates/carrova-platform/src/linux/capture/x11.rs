//! X11 capture: the root window through MIT-SHM `GetImage` into a
//! server-created segment (SHM 1.2), read back with `pread`, so no
//! `mmap` and no `unsafe`. Grabs happen when asked, so the newest frame
//! is always the one just taken.

use std::fs::File;
use std::os::unix::fs::FileExt;
use std::time::Instant;

use x11rb::connection::Connection;
use x11rb::protocol::shm::ConnectionExt as _;
use x11rb::protocol::xproto::{ConnectionExt as _, ImageFormat, ImageOrder, Window};
use x11rb::rust_connection::RustConnection;

use crate::{PixelFormat, PlatformError, RawFrame, Size};

use super::Source;

/// What X11 failures are reported against.
const DISPLAY: &str = "X11 display";

fn err(e: impl std::fmt::Display) -> PlatformError {
    PlatformError::Io {
        path: DISPLAY.into(),
        source: std::io::Error::other(e.to_string()),
    }
}

/// The root window of the default screen, grabbed whole.
pub(super) struct X11Source {
    conn: RustConnection,
    root: Window,
    size: Size,
    /// Shared segment sized for `size`, with its id.
    segment: Option<(u32, File)>,
    pixels: Vec<u8>,
}

impl std::fmt::Debug for X11Source {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("X11Source")
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

impl X11Source {
    /// Connects to `$DISPLAY`; needs a 24/32-bit little-endian root and
    /// MIT-SHM 1.2.
    pub(super) fn connect() -> Result<Self, PlatformError> {
        let (conn, screen) = x11rb::connect(None).map_err(err)?;
        let setup = conn.setup();
        let root = setup.roots.get(screen).ok_or_else(|| err("no X screen"))?;
        if !matches!(root.root_depth, 24 | 32) || setup.image_byte_order != ImageOrder::LSB_FIRST {
            return Err(PlatformError::Unsupported("X11 root depth or byte order"));
        }
        let version = conn
            .shm_query_version()
            .map_err(err)?
            .reply()
            .map_err(err)?;
        if (version.major_version, version.minor_version) < (1, 2) {
            return Err(PlatformError::Unsupported("X11 MIT-SHM 1.2"));
        }
        let (root, size) = (
            root.root,
            Size {
                w: u32::from(root.width_in_pixels),
                h: u32::from(root.height_in_pixels),
            },
        );
        Ok(Self {
            conn,
            root,
            size,
            segment: None,
            pixels: Vec::new(),
        })
    }

    /// The root's size now (it changes with the monitor layout).
    fn root_size(&self) -> Result<Size, PlatformError> {
        let geometry = self
            .conn
            .get_geometry(self.root)
            .map_err(err)?
            .reply()
            .map_err(err)?;
        Ok(Size {
            w: u32::from(geometry.width),
            h: u32::from(geometry.height),
        })
    }

    /// A segment for `size`, replacing one of another size.
    fn segment(&mut self, size: Size) -> Result<u32, PlatformError> {
        if self.size != size
            && let Some((old, _)) = self.segment.take()
        {
            self.conn.shm_detach(old).map_err(err)?;
        }
        self.size = size;
        if let Some((id, _)) = &self.segment {
            return Ok(*id);
        }
        let bytes = frame_len(size)?;
        let id = self.conn.generate_id().map_err(err)?;
        let reply = self
            .conn
            .shm_create_segment(id, bytes, false)
            .map_err(err)?
            .reply()
            .map_err(err)?;
        self.segment = Some((id, File::from(reply.shm_fd)));
        Ok(id)
    }
}

/// Bytes in a 4-byte-per-pixel picture of `size`.
fn frame_len(size: Size) -> Result<u32, PlatformError> {
    size.w
        .checked_mul(size.h)
        .and_then(|px| px.checked_mul(4))
        .ok_or_else(|| err("screen too large"))
}

impl Source for X11Source {
    fn next(&mut self, _deadline: Instant) -> Result<Option<RawFrame<'_>>, PlatformError> {
        let size = self.root_size()?;
        let id = self.segment(size)?;
        let (w, h) = (
            u16::try_from(size.w).map_err(err)?,
            u16::try_from(size.h).map_err(err)?,
        );
        self.conn
            .shm_get_image(
                self.root,
                0,
                0,
                w,
                h,
                u32::MAX,
                ImageFormat::Z_PIXMAP.into(),
                id,
                0,
            )
            .map_err(err)?
            .reply()
            .map_err(err)?;
        self.pixels.resize(frame_len(size)? as usize, 0);
        if let Some((_, file)) = &self.segment {
            file.read_exact_at(&mut self.pixels, 0)
                .map_err(|e| PlatformError::io(DISPLAY, e))?;
        }
        Ok(Some(RawFrame {
            size,
            stride: size.w * 4,
            format: PixelFormat::Bgrx,
            data: &self.pixels,
        }))
    }

    fn size(&self) -> Size {
        self.size
    }
}
