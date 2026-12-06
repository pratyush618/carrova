//! Screen-share media on computers: raw captured pixels to I420, then
//! realtime VP8 through the system libvpx (feature `screen`, Linux).

pub(crate) mod convert;
pub(crate) mod vp8;

use crate::Size;

/// Byte order of a 4-byte-per-pixel captured frame (the fourth byte is
/// ignored).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelFormat {
    /// Blue, green, red, unused (PipeWire `BGRx`, X11 on little-endian).
    Bgrx,
    /// Red, green, blue, unused.
    Rgbx,
}

/// One captured picture, borrowed from the capture backend.
#[derive(Clone, Copy)]
pub struct RawFrame<'a> {
    /// Picture size in pixels.
    pub size: Size,
    /// Bytes from the start of one row to the next (≥ 4 × width).
    pub stride: u32,
    /// Byte order of each pixel.
    pub format: PixelFormat,
    /// The pixels, `stride` bytes per row.
    pub data: &'a [u8],
}

impl std::fmt::Debug for RawFrame<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RawFrame")
            .field("size", &self.size)
            .field("stride", &self.stride)
            .field("format", &self.format)
            .field("len", &self.data.len())
            .finish()
    }
}

#[cfg(test)]
#[path = "../../tests/media/unit.rs"]
mod tests;
