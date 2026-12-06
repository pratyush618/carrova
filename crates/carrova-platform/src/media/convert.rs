//! Captured BGRx/RGBx pixels to I420 (BT.601 limited range, what VP8
//! decoders assume), box-scaled to the output size.

use super::{PixelFormat, RawFrame};
use crate::{PlatformError, Size};

/// Longest picture edge sent in v1.
const MAX_EDGE: u32 = 1920;

/// Converts `frame` into `buf` as I420 (Y plane, then U, then V) at `out`,
/// capped to a 1920 px long edge and rounded down to even dimensions;
/// returns the size actually used.
pub(crate) fn to_i420(
    frame: &RawFrame<'_>,
    out: Size,
    buf: &mut Vec<u8>,
) -> Result<Size, PlatformError> {
    check(frame)?;
    let out = fit(out);
    let (ow, oh) = (out.w as usize, out.h as usize);
    let luma = ow * oh;
    buf.clear();
    buf.resize(luma + luma / 2, 0);
    let (y_plane, chroma) = buf.split_at_mut(luma);
    let (u_plane, v_plane) = chroma.split_at_mut(luma / 4);

    let (ri, bi) = match frame.format {
        PixelFormat::Bgrx => (2, 0),
        PixelFormat::Rgbx => (0, 2),
    };
    let stride = frame.stride as usize;
    // Mean RGB of the source box behind one output pixel.
    let mean = |(x0, x1): (usize, usize), (y0, y1): (usize, usize)| -> [i32; 3] {
        let mut sum = [0u64; 3];
        for y in y0..y1 {
            let row = &frame.data[y * stride + x0 * 4..y * stride + x1 * 4];
            for px in row.as_chunks::<4>().0 {
                sum[0] += u64::from(px[ri]);
                sum[1] += u64::from(px[1]);
                sum[2] += u64::from(px[bi]);
            }
        }
        let n = ((x1 - x0) * (y1 - y0)) as u64;
        sum.map(|c| (c / n) as i32)
    };

    let mut planes = Planes {
        y: y_plane,
        u: u_plane,
        v: v_plane,
        w: ow,
    };
    if frame.size == out {
        // Fast path (the common 1080p case): one source pixel per output.
        let rgb = |px: &[u8]| [i32::from(px[ri]), i32::from(px[1]), i32::from(px[bi])];
        for cy in 0..oh / 2 {
            let top = &frame.data[2 * cy * stride..][..ow * 4];
            let bottom = &frame.data[(2 * cy + 1) * stride..][..ow * 4];
            for (cx, (t, b)) in top
                .as_chunks::<8>()
                .0
                .iter()
                .zip(bottom.as_chunks::<8>().0)
                .enumerate()
            {
                planes.put(
                    cx,
                    cy,
                    [rgb(&t[..4]), rgb(&t[4..]), rgb(&b[..4]), rgb(&b[4..])],
                );
            }
        }
    } else if frame.size.w == 2 * out.w && frame.size.h == 2 * out.h {
        // Exactly half (4K → 1080p, 50 % scale): each output pixel is the
        // mean of a 2×2 source block, read straight from four rows.
        let mean2 = |top: &[u8], bottom: &[u8]| -> [i32; 3] {
            let sum = |c: usize| {
                i32::from(top[c])
                    + i32::from(top[4 + c])
                    + i32::from(bottom[c])
                    + i32::from(bottom[4 + c])
            };
            [sum(ri) / 4, sum(1) / 4, sum(bi) / 4]
        };
        for cy in 0..oh / 2 {
            let row = |i: usize| &frame.data[(4 * cy + i) * stride..][..ow * 8];
            let rows = [row(0), row(1), row(2), row(3)];
            for cx in 0..ow / 2 {
                let px = |r: usize, half: usize| {
                    let at = cx * 16 + half * 8;
                    mean2(&rows[r][at..at + 8], &rows[r + 1][at..at + 8])
                };
                planes.put(cx, cy, [px(0, 0), px(0, 1), px(2, 0), px(2, 1)]);
            }
        }
    } else {
        // shortcut: other ratios use the box scaler, ~26 ms for 4K (S3);
        // capture lands 4K on exactly half (fast path above), add a faster
        // general scaler if other large sources must hold 30 fps.
        let xs = spans(frame.size.w, out.w);
        let ys = spans(frame.size.h, out.h);
        for cy in 0..oh / 2 {
            for cx in 0..ow / 2 {
                let px = |dx: usize, dy: usize| mean(xs[2 * cx + dx], ys[2 * cy + dy]);
                planes.put(cx, cy, [px(0, 0), px(1, 0), px(0, 1), px(1, 1)]);
            }
        }
    }
    Ok(out)
}

/// The three I420 planes of the output picture, `w` pixels wide.
struct Planes<'a> {
    y: &'a mut [u8],
    u: &'a mut [u8],
    v: &'a mut [u8],
    w: usize,
}

impl Planes<'_> {
    /// Writes the 2×2 block at chroma position (`cx`, `cy`) from its four
    /// RGB pixels (top-left, top-right, bottom-left, bottom-right).
    #[inline]
    fn put(&mut self, cx: usize, cy: usize, block: [[i32; 3]; 4]) {
        let mut sum = [0; 3];
        for (i, [r, g, b]) in block.into_iter().enumerate() {
            let at = (2 * cy + i / 2) * self.w + 2 * cx + i % 2;
            self.y[at] = (((66 * r + 129 * g + 25 * b + 128) >> 8) + 16) as u8;
            sum = [sum[0] + r, sum[1] + g, sum[2] + b];
        }
        let [r, g, b] = sum.map(|c| (c + 2) / 4);
        let at = cy * (self.w / 2) + cx;
        self.u[at] = (((-38 * r - 74 * g + 112 * b + 128) >> 8) + 128) as u8;
        self.v[at] = (((112 * r - 94 * g - 18 * b + 128) >> 8) + 128) as u8;
    }
}

/// Refuses a frame whose buffer does not hold `size` at `stride`.
fn check(frame: &RawFrame<'_>) -> Result<(), PlatformError> {
    let Size { w, h } = frame.size;
    let row = u64::from(w) * 4;
    let stride = u64::from(frame.stride);
    let need = stride * u64::from(h.saturating_sub(1)) + row;
    if w == 0 || h == 0 || stride < row || (frame.data.len() as u64) < need {
        return Err(PlatformError::InvalidInput(
            "raw frame does not match its size",
        ));
    }
    Ok(())
}

/// `out` capped to [`MAX_EDGE`] (aspect kept), then rounded down to even.
pub(crate) fn fit(out: Size) -> Size {
    let long = out.w.max(out.h);
    let cap = |v: u32| {
        if long > MAX_EDGE {
            (u64::from(v) * u64::from(MAX_EDGE) / u64::from(long)) as u32
        } else {
            v
        }
    };
    Size {
        w: (cap(out.w) & !1).max(2),
        h: (cap(out.h) & !1).max(2),
    }
}

/// For each of `out` output pixels, the `[start, end)` source range it
/// averages (never empty).
fn spans(src: u32, out: u32) -> Vec<(usize, usize)> {
    let (src, out) = (u64::from(src), u64::from(out));
    (0..out)
        .map(|i| {
            let start = i * src / out;
            let end = ((i + 1) * src / out).max(start + 1);
            (start as usize, end as usize)
        })
        .collect()
}
