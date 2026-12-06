//! Realtime VP8 over the system libvpx: CBR, error resilient, keyframes
//! on request plus every 10 s.

use std::num::NonZero;
use std::time::Duration;

use vpx_rs::enc::ctrl::{EncoderControlSet, Vp8ScreenContentMode};
use vpx_rs::enc::{CodecId, ErrorResilient, KeyFrameMode};
use vpx_rs::{
    Encoder, EncoderConfig, EncoderFrameFlags, EncodingDeadline, ImageFormat, Packet, RateControl,
    Timebase, YUVImageData,
};

use crate::{CaptureTarget, EncodedFrame, PlatformError, Size};

/// A keyframe at least this often, so a viewer that lost one recovers.
const KEY_INTERVAL_US: u64 = 10_000_000;
/// libvpx speed for realtime VP8 (-16 fastest .. -4); -8 holds 1080p
/// inside the 15 ms budget on the reference laptop (spec, S3).
const CPU_USED: i32 = -8;
/// Encoder threads: the spec budgets ≤ 1.5 cores for encoding.
const THREADS: u32 = 2;

/// Realtime VP8 encoder for one picture size; a new size needs a new
/// encoder.
#[derive(Debug)]
pub(crate) struct Vp8Encoder {
    inner: Encoder<u8>,
    size: Size,
    target: CaptureTarget,
    /// The bitrate `inner` was built with.
    built_kbps: u32,
    last_key_us: Option<u64>,
}

impl Vp8Encoder {
    /// An encoder for I420 pictures of `size` (even dimensions), aiming
    /// at `target`.
    pub(crate) fn new(size: Size, target: CaptureTarget) -> Result<Self, PlatformError> {
        Ok(Self {
            inner: build(size, target.bitrate_kbps)?,
            size,
            target,
            built_kbps: target.bitrate_kbps,
            last_key_us: None,
        })
    }

    /// Encodes one I420 picture (`pts_us` increasing); the result is a
    /// keyframe when `force_key`, on the first frame, after a bitrate
    /// change and every 10 s. `Ok(None)` if libvpx produced no frame.
    pub(crate) fn encode(
        &mut self,
        i420: &[u8],
        pts_us: u64,
        force_key: bool,
    ) -> Result<Option<EncodedFrame>, PlatformError> {
        if self.built_kbps != self.target.bitrate_kbps {
            // shortcut: vpx-rs 0.2 has no runtime config update, so a new
            // bitrate rebuilds the encoder (one keyframe per change, at most
            // 1/s from rate control); switch to a config update once vpx-rs
            // exposes `vpx_codec_enc_config_set`.
            self.inner = build(self.size, self.target.bitrate_kbps)?;
            self.built_kbps = self.target.bitrate_kbps;
            self.last_key_us = None;
        }
        let due = self
            .last_key_us
            .is_none_or(|key| pts_us.saturating_sub(key) >= KEY_INTERVAL_US);
        let flags = if force_key || due {
            EncoderFrameFlags::FORCE_KF
        } else {
            EncoderFrameFlags::empty()
        };
        let image = YUVImageData::from_raw_data(
            ImageFormat::I420,
            self.size.w as usize,
            self.size.h as usize,
            i420,
        )?;
        let pts =
            i64::try_from(pts_us).map_err(|_| PlatformError::InvalidInput("pts too large"))?;
        let duration = 1_000_000 / u64::from(self.target.fps.max(1));

        let mut frame = None;
        let packets = self
            .inner
            .encode(pts, duration, image, EncodingDeadline::Realtime, flags)?;
        for packet in packets {
            if let Packet::CompressedFrame(f) = packet {
                frame = Some(EncodedFrame {
                    key: f.flags.is_key,
                    pts_us,
                    data: f.data,
                });
            }
        }
        if frame.as_ref().is_some_and(|f| f.key) {
            self.last_key_us = Some(pts_us);
        }
        Ok(frame)
    }

    /// Aims the following frames at `target` (bitrate and frame rate; the
    /// caller applies `scale_pct` to the picture size).
    pub(crate) fn set_target(&mut self, target: CaptureTarget) {
        self.target = target;
    }
}

fn build(size: Size, bitrate_kbps: u32) -> Result<Encoder<u8>, PlatformError> {
    let micros = Timebase {
        num: NonZero::<u32>::MIN,
        den: NonZero::new(1_000_000).ok_or(PlatformError::InvalidInput("timebase"))?,
    };
    let mut cfg = EncoderConfig::<u8>::new(
        CodecId::VP8,
        size.w,
        size.h,
        micros,
        RateControl::ConstantBitRate(bitrate_kbps),
    )?;
    cfg.threads = THREADS;
    cfg.lag_in_frames = 0;
    cfg.error_resilient = ErrorResilient::DEFAULT;
    // Keyframes only when asked or due (see `encode`), never by libvpx.
    cfg.kf_mode = KeyFrameMode::Disabled;
    // Frames are skipped at capture, never after encoding (spec, queues).
    cfg.rc_dropframe_thresh = 0;
    cfg.rc_resize_allowed = None;
    cfg.rc_buf_sz = Duration::from_millis(1000);
    cfg.rc_buf_initial_sz = Duration::from_millis(500);
    cfg.rc_buf_optimal_sz = Duration::from_millis(600);
    let mut encoder = Encoder::new(cfg)?;
    encoder.codec_control_set(EncoderControlSet::CpuUsed(CPU_USED))?;
    encoder.codec_control_set(EncoderControlSet::Vp8ScreenContentMode(
        Vp8ScreenContentMode::On,
    ))?;
    Ok(encoder)
}

impl From<vpx_rs::Error> for PlatformError {
    fn from(e: vpx_rs::Error) -> Self {
        Self::Encoder(e.to_string())
    }
}
