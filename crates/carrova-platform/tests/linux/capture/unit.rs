use std::collections::VecDeque;
use std::ffi::OsStr;
use std::time::{Duration, Instant};

use ashpd::desktop::ResponseError;

use super::portal::{Slot, portal_error};
use super::{Backend, KeepAlive, LinuxCapture, Source, out_size, pick_backend};
use crate::{CaptureRequest, Codec, PixelFormat, PlatformError, RawFrame, ScreenCapture, Size};

fn size(w: u32, h: u32) -> Size {
    Size { w, h }
}

const FULL_HD: Size = Size { w: 1920, h: 1080 };

#[test]
fn pick_backend_wayland_vs_x11() {
    let os = |s: &'static str| Some(OsStr::new(s));
    let cases = [
        (os("wayland"), os("wayland-0"), Backend::Wayland),
        (os("wayland"), None, Backend::Wayland),
        (os("x11"), None, Backend::X11),
        // Session type wins over a stray WAYLAND_DISPLAY (nested session).
        (os("x11"), os("wayland-0"), Backend::X11),
        (None, os("wayland-0"), Backend::Wayland),
        (os("tty"), os("wayland-0"), Backend::Wayland),
        (None, os(""), Backend::X11),
        (None, None, Backend::X11),
    ];
    for (session, display, want) in cases {
        assert_eq!(
            pick_backend(session, display),
            want,
            "{session:?} {display:?}"
        );
    }
}

#[test]
fn unchanged_frame_skipped_until_keepalive() {
    let (a, b) = (blake3::hash(b"a"), blake3::hash(b"b"));
    let t0 = Instant::now();
    let at = |ms: u64| t0 + Duration::from_millis(ms);
    let mut keep = KeepAlive::default();
    assert!(keep.admit(a, at(0), false), "first frame");
    assert!(!keep.admit(a, at(33), false), "unchanged");
    assert!(!keep.admit(a, at(999), false), "unchanged, under 1 s");
    assert!(keep.admit(a, at(1000), false), "1 fps keep-alive");
    assert!(keep.admit(b, at(1033), false), "changed");
    assert!(!keep.admit(b, at(1066), false));
    assert!(keep.admit(b, at(1099), true), "key requested");
}

#[test]
fn portal_response_codes_map_to_errors() {
    let cancelled = portal_error(ashpd::Error::Response(ResponseError::Cancelled));
    assert!(matches!(cancelled, PlatformError::Denied), "{cancelled:?}");
    let other = portal_error(ashpd::Error::Response(ResponseError::Other));
    assert!(matches!(other, PlatformError::Io { .. }), "{other:?}");
    let none = portal_error(ashpd::Error::NoResponse);
    assert!(matches!(none, PlatformError::Io { .. }), "{none:?}");
}

#[test]
fn out_size_fits_and_scales() {
    let cases = [
        (size(3840, 2160), FULL_HD, 100, size(1920, 1080)),
        (size(1920, 1080), FULL_HD, 50, size(960, 540)),
        (size(2560, 1440), FULL_HD, 100, size(1920, 1080)),
        (size(1366, 768), FULL_HD, 100, size(1366, 768)),
        // Taller than wide: height-limited.
        (size(1080, 1920), FULL_HD, 100, size(606, 1080)),
        // Long edge capped at 1920 even if `max` allows more.
        (size(3840, 2160), size(3840, 2160), 100, size(1920, 1080)),
        (size(1281, 721), FULL_HD, 100, size(1280, 720)),
    ];
    for (src, max, pct, want) in cases {
        assert_eq!(
            out_size(src, max, pct),
            want,
            "{src:?} in {max:?} at {pct} %"
        );
    }
}

#[test]
fn slot_keeps_newest_and_ends() {
    let slot = Slot::default();
    let soon = || Instant::now() + Duration::from_millis(20);
    assert!(slot.take(soon()).unwrap().is_none(), "nothing yet");
    slot.put(size(1, 1), 4, PixelFormat::Bgrx, &[1, 0, 0, 0]);
    slot.put(size(1, 1), 4, PixelFormat::Bgrx, &[2, 0, 0, 0]);
    let frame = slot.take(soon()).unwrap().unwrap();
    assert_eq!(frame.data, [2, 0, 0, 0], "newest only");
    assert!(slot.take(soon()).unwrap().is_none(), "taken once");
    slot.end();
    assert!(matches!(slot.take(soon()), Err(PlatformError::Ended)));
}

/// Hands out queued frames, then nothing.
struct Frames {
    queue: VecDeque<(Size, Vec<u8>)>,
    current: Option<(Size, Vec<u8>)>,
}

impl Source for Frames {
    fn next(&mut self, _deadline: Instant) -> Result<Option<RawFrame<'_>>, PlatformError> {
        self.current = self.queue.pop_front();
        Ok(self.current.as_ref().map(|(size, data)| RawFrame {
            size: *size,
            stride: size.w * 4,
            format: PixelFormat::Bgrx,
            data,
        }))
    }

    fn size(&self) -> Size {
        self.queue.front().map_or(FULL_HD, |f| f.0)
    }
}

fn capture(frames: &[(Size, u8)]) -> LinuxCapture {
    let queue = frames
        .iter()
        .map(|&(s, seed)| {
            let data = (0..s.w * s.h * 4)
                .map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8 ^ seed)
                .collect();
            (s, data)
        })
        .collect();
    LinuxCapture::new(
        Box::new(Frames {
            queue,
            current: None,
        }),
        FULL_HD,
    )
}

const WAIT: Duration = Duration::from_millis(100);

#[test]
fn size_change_new_config_and_key() {
    let mut cap = capture(&[(size(64, 48), 1), (size(64, 48), 2), (size(32, 24), 3)]);
    assert_eq!(cap.config().size, size(64, 48));
    assert_eq!(cap.config().codec, Codec::Vp8);
    assert!(cap.next_frame(WAIT).unwrap().unwrap().key, "first is key");
    assert!(!cap.next_frame(WAIT).unwrap().unwrap().key);
    let resized = cap.next_frame(WAIT).unwrap().unwrap();
    assert_eq!(cap.config().size, size(32, 24));
    assert!(resized.key, "first after a resize is key");
    assert!(cap.next_frame(WAIT).unwrap().is_none(), "no more frames");
}

#[test]
fn static_frame_skipped_unless_key_asked() {
    let same = [(size(64, 48), 1); 3];
    let mut cap = capture(&same);
    assert!(cap.next_frame(WAIT).unwrap().is_some());
    assert!(
        cap.next_frame(WAIT).unwrap().is_none(),
        "unchanged frames skipped"
    );
    assert_eq!(cap.restore_token(), None);

    let mut cap = capture(&same);
    cap.next_frame(WAIT).unwrap();
    cap.keyframe();
    let frame = cap.next_frame(WAIT).unwrap().unwrap();
    assert!(frame.key, "a key request sends it anyway");
}

/// Live: captures 3 s of `$DISPLAY` into memory and prints counts and
/// timings only (never pixels). Run by hand on an X11 session, release:
/// `cargo test -p carrova-platform --features screen --release --lib -- --ignored capture_smoke_live --nocapture`
#[test]
#[ignore = "captures the real screen; run by hand"]
fn capture_smoke_live() {
    let env = super::super::LinuxEnv::from_process();
    let req = CaptureRequest {
        max_size: FULL_HD,
        codecs: vec![Codec::Vp8],
        restore_token: None,
        peer: String::new(),
    };
    let mut cap = super::start(&env, &req).unwrap();
    let cpu0 = cpu_ms();
    let t0 = Instant::now();
    let (mut frames, mut keys, mut bytes, mut sizes) = (0u32, 0u32, 0usize, Vec::new());
    while t0.elapsed() < Duration::from_secs(3) {
        if let Some(f) = cap.next_frame(WAIT).unwrap() {
            frames += 1;
            keys += u32::from(f.key);
            bytes += f.data.len();
            let s = cap.config().size;
            if !sizes.contains(&s) {
                sizes.push(s);
            }
        }
    }
    let cpu = cpu_ms() - cpu0;
    drop(cap);
    eprintln!(
        "sent {frames} frames ({keys} keys, {} KB) at {sizes:?}; CPU {cpu} ms in 3 s ({:.0} % of a core)",
        bytes / 1024,
        cpu as f64 / 30.0
    );

    // Per-stage cost of one forced frame, averaged over 30 grabs.
    let mut x11 = super::x11::X11Source::connect().unwrap();
    let mut i420 = Vec::new();
    let (mut grab, mut hash, mut convert) = (0.0, 0.0, 0.0);
    let mut src = size(0, 0);
    for _ in 0..30 {
        let t = Instant::now();
        let frame = x11.next(Instant::now()).unwrap().unwrap();
        grab += t.elapsed().as_secs_f64();
        let t = Instant::now();
        std::hint::black_box(blake3::hash(frame.data));
        hash += t.elapsed().as_secs_f64();
        let t = Instant::now();
        crate::media::convert::to_i420(&frame, out_size(frame.size, FULL_HD, 100), &mut i420)
            .unwrap();
        convert += t.elapsed().as_secs_f64();
        src = frame.size;
    }
    let ms = |s: f64| s * 1000.0 / 30.0;
    eprintln!(
        "source {src:?}: grab {:.2} ms, hash {:.2} ms, convert {:.2} ms per frame",
        ms(grab),
        ms(hash),
        ms(convert)
    );
}

/// This process's user + system CPU time in ms (`/proc/self/stat`).
fn cpu_ms() -> u64 {
    let stat = std::fs::read_to_string("/proc/self/stat").unwrap();
    let fields: Vec<&str> = stat
        .rsplit_once(')')
        .unwrap()
        .1
        .split_whitespace()
        .collect();
    // utime and stime are fields 14 and 15; this slice starts at field 3.
    let ticks: u64 = fields[11].parse::<u64>().unwrap() + fields[12].parse::<u64>().unwrap();
    ticks * 10 // USER_HZ is 100 on Linux.
}
