use std::time::Instant;

use super::convert::to_i420;
use super::vp8::Vp8Encoder;
use super::{PixelFormat, RawFrame};
use crate::{CaptureTarget, Size};

const TARGET: CaptureTarget = CaptureTarget {
    bitrate_kbps: 4000,
    fps: 30,
    scale_pct: 100,
};

fn size(w: u32, h: u32) -> Size {
    Size { w, h }
}

fn solid(w: u32, h: u32, px: [u8; 4]) -> Vec<u8> {
    px.repeat((w * h) as usize)
}

/// Deterministic noise (xorshift), different for every `seed`.
fn noise(len: usize, seed: u32) -> Vec<u8> {
    let mut x = seed.wrapping_mul(2_654_435_761) | 1;
    (0..len)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x.to_le_bytes()[0]
        })
        .collect()
}

fn convert(frame: &RawFrame<'_>, out: Size) -> (Size, Vec<u8>) {
    let mut buf = Vec::new();
    let used = to_i420(frame, out, &mut buf).unwrap();
    (used, buf)
}

/// The (Y, U, V) of the first pixel of an I420 picture of `size`.
fn first_yuv(size: Size, buf: &[u8]) -> (u8, u8, u8) {
    let luma = (size.w * size.h) as usize;
    (buf[0], buf[luma], buf[luma + luma / 4])
}

#[test]
fn i420_of_solid_colour_matches_bt601() {
    let s = size(4, 4);
    let cases = [
        (PixelFormat::Bgrx, [0, 0, 255, 0], (82, 90, 240)),
        (PixelFormat::Rgbx, [255, 0, 0, 0], (82, 90, 240)),
        (PixelFormat::Bgrx, [255, 255, 255, 0], (235, 128, 128)),
    ];
    for (format, px, want) in cases {
        let data = solid(4, 4, px);
        let frame = RawFrame {
            size: s,
            stride: 16,
            format,
            data: &data,
        };
        let (used, buf) = convert(&frame, s);
        assert_eq!(used, s);
        assert_eq!(buf.len(), 24);
        assert_eq!(first_yuv(s, &buf), want, "{format:?} {px:?}");
    }
}

#[test]
fn scales_3840x2160_to_1920x1080() {
    let data = solid(3840, 2160, [0, 0, 255, 0]);
    let frame = RawFrame {
        size: size(3840, 2160),
        stride: 3840 * 4,
        format: PixelFormat::Bgrx,
        data: &data,
    };
    let (used, buf) = convert(&frame, size(3840, 2160));
    assert_eq!(used, size(1920, 1080));
    assert_eq!(buf.len(), 1920 * 1080 * 3 / 2);
    assert_eq!(first_yuv(used, &buf), (82, 90, 240));
}

#[test]
fn half_scale_matches_prescaled_frame() {
    // The 2:1 fast path equals converting a frame pre-averaged in 2×2
    // blocks (truncating, like the box scaler) at 1:1. Padded stride.
    let (w, h, stride) = (16usize, 12usize, 18usize * 4);
    let src = noise(stride * h, 7);
    let mut half = Vec::new();
    for y in 0..h / 2 {
        for x in 0..w / 2 {
            for c in 0..4 {
                let at = |dx: usize, dy: usize| {
                    u32::from(src[(2 * y + dy) * stride + (2 * x + dx) * 4 + c])
                };
                half.push(((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1)) / 4) as u8);
            }
        }
    }
    for format in [PixelFormat::Bgrx, PixelFormat::Rgbx] {
        let frame = RawFrame {
            size: size(16, 12),
            stride: stride as u32,
            format,
            data: &src,
        };
        let pre = RawFrame {
            size: size(8, 6),
            stride: 8 * 4,
            format,
            data: &half,
        };
        assert_eq!(convert(&frame, size(8, 6)), convert(&pre, size(8, 6)));
    }
}

#[test]
fn odd_size_rounded_to_even() {
    // A padded stride (8 px) must be honoured.
    let data = solid(8, 5, [255, 255, 255, 0]);
    let frame = RawFrame {
        size: size(7, 5),
        stride: 32,
        format: PixelFormat::Bgrx,
        data: &data,
    };
    let (used, buf) = convert(&frame, size(7, 5));
    assert_eq!(used, size(6, 4));
    assert_eq!(buf.len(), 6 * 4 * 3 / 2);
}

#[test]
fn short_buffer_is_refused() {
    let data = vec![0; 15];
    let frame = RawFrame {
        size: size(2, 2),
        stride: 8,
        format: PixelFormat::Bgrx,
        data: &data,
    };
    assert!(to_i420(&frame, size(2, 2), &mut Vec::new()).is_err());
}

fn noise_i420(s: Size, seed: u32) -> Vec<u8> {
    noise((s.w * s.h * 3 / 2) as usize, seed)
}

#[test]
fn first_frame_is_key() {
    let s = size(320, 240);
    let mut enc = Vp8Encoder::new(s, TARGET).unwrap();
    let first = enc.encode(&noise_i420(s, 1), 0, false).unwrap().unwrap();
    assert!(first.key);
    assert_eq!(first.pts_us, 0);
    let second = enc
        .encode(&noise_i420(s, 2), 33_333, false)
        .unwrap()
        .unwrap();
    assert!(!second.key);
}

#[test]
fn forced_keyframe_is_key() {
    let s = size(320, 240);
    let mut enc = Vp8Encoder::new(s, TARGET).unwrap();
    for (i, force) in [false, false, true].into_iter().enumerate() {
        let pts = i as u64 * 33_333;
        let frame = enc.encode(&noise_i420(s, 7), pts, force).unwrap().unwrap();
        assert_eq!(frame.key, i == 0 || force, "frame {i}");
    }
}

#[test]
fn keyframe_every_ten_seconds() {
    let s = size(64, 64);
    let mut enc = Vp8Encoder::new(s, TARGET).unwrap();
    let keys: Vec<bool> = [0, 5_000_000, 9_999_999, 10_000_000, 15_000_000]
        .into_iter()
        .map(|pts| {
            enc.encode(&noise_i420(s, 3), pts, false)
                .unwrap()
                .unwrap()
                .key
        })
        .collect();
    assert_eq!(keys, [true, false, false, true, false]);
}

#[test]
fn wrong_i420_length_is_refused() {
    let mut enc = Vp8Encoder::new(size(64, 64), TARGET).unwrap();
    assert!(enc.encode(&[0; 10], 0, false).is_err());
}

#[test]
fn bitrate_change_lowers_frame_size() {
    let s = size(320, 240);
    let mut enc = Vp8Encoder::new(s, TARGET).unwrap();
    let mut pts = 0;
    let mut mean_size = |enc: &mut Vp8Encoder| {
        let mut sizes = Vec::new();
        for i in 0..30 {
            // Low-contrast noise: 4000 kbps can spend more, 500 cannot.
            let pic: Vec<u8> = noise_i420(s, i + pts as u32)
                .iter()
                .map(|v| 112 + v / 8)
                .collect();
            let frame = enc.encode(&pic, pts, false);
            pts += 33_333;
            let frame = frame.unwrap().unwrap();
            // Skip the key and the rate controller's settling frames.
            if i >= 10 {
                sizes.push(frame.data.len());
            }
        }
        sizes.iter().sum::<usize>() / sizes.len()
    };
    let high = mean_size(&mut enc);
    enc.set_target(CaptureTarget {
        bitrate_kbps: 500,
        ..TARGET
    });
    let low = mean_size(&mut enc);
    assert!(low * 2 <= high, "4000 kbps: {high} B, 500 kbps: {low} B");
}

/// Budget: convert + encode ≤ 15 ms per 1080p frame on the reference
/// laptop. Run by hand in release:
/// `cargo test -p carrova-platform --features screen --release -- --ignored encode_1080p`
#[test]
#[ignore = "perf; run by hand in release"]
fn encode_1080p_under_budget() {
    let s = size(1920, 1080);
    // A screen-like picture: flat background, text-like noise in bands.
    let mut bgrx = solid(1920, 1080, [240, 240, 240, 0]);
    for (row, chunk) in bgrx.chunks_mut(1920 * 4).enumerate() {
        if row % 24 < 12 {
            chunk[..1600 * 4].copy_from_slice(&noise(1600 * 4, row as u32));
        }
    }
    let mut enc = Vp8Encoder::new(s, TARGET).unwrap();
    let mut buf = Vec::new();
    let (mut convert_t, mut encode_t) = (0.0, 0.0);
    let frames = 120u32;
    for i in 0..frames {
        // Scroll by one row per frame so every frame has motion.
        let shift = (i as usize % 1080) * 1920 * 4;
        bgrx.rotate_left(shift.min(1920 * 4));
        let frame = RawFrame {
            size: s,
            stride: 1920 * 4,
            format: PixelFormat::Bgrx,
            data: &bgrx,
        };
        let t = Instant::now();
        to_i420(&frame, s, &mut buf).unwrap();
        convert_t += t.elapsed().as_secs_f64();
        let t = Instant::now();
        enc.encode(&buf, u64::from(i) * 33_333, false).unwrap();
        encode_t += t.elapsed().as_secs_f64();
    }
    // Informational: a 4K screen is halved to 1080p (2:1 fast path).
    let uhd = solid(3840, 2160, [240, 240, 240, 0]);
    let frame = RawFrame {
        size: size(3840, 2160),
        stride: 3840 * 4,
        format: PixelFormat::Bgrx,
        data: &uhd,
    };
    let t = Instant::now();
    for _ in 0..10 {
        to_i420(&frame, frame.size, &mut buf).unwrap();
    }
    eprintln!(
        "2160p -> 1080p convert {:.2} ms/frame",
        t.elapsed().as_secs_f64() * 100.0
    );

    let per = |t: f64| t * 1000.0 / f64::from(frames);
    let (c, e) = (per(convert_t), per(encode_t));
    eprintln!("1080p: convert {c:.2} ms/frame, encode {e:.2} ms/frame");
    assert!(c + e <= 15.0, "convert {c:.2} + encode {e:.2} ms > 15 ms");
}
