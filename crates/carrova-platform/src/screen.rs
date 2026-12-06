//! What a shared screen is made of: codecs, sizes, the encoder's config,
//! encoded frames and the rate capture aims for. Plain OS-neutral data,
//! defined once here so capture, the link lanes and the views share it.

use std::fmt;

use serde::{Deserialize, Serialize};

/// A video codec a screen can be encoded in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum Codec {
    /// H.264, only from an OS or device encoder.
    H264,
    /// VP8.
    Vp8,
    /// A codec sent by a newer peer; never picked.
    #[serde(other)]
    Unknown,
}

/// A picture size in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Size {
    /// Width.
    pub w: u32,
    /// Height.
    pub h: u32,
}

/// How the frames that follow are encoded; a new one precedes the first
/// frame after any change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct VideoConfig {
    /// The codec.
    pub codec: Codec,
    /// Picture size.
    pub size: Size,
    /// Codec description the decoder needs (H.264: avcC); `None` for VP8.
    // A CBOR byte string, not an int array (which would double its size).
    #[serde(with = "serde_bytes", default)]
    #[cfg_attr(feature = "ts", ts(type = "Array<number> | null"))]
    pub description: Option<Vec<u8>>,
}

/// One encoded frame. Its `Debug` shows the length, never the bytes.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct EncodedFrame {
    /// Whether it decodes on its own (a keyframe).
    pub key: bool,
    /// Presentation time in microseconds.
    pub pts_us: u64,
    /// The encoded bytes.
    pub data: Vec<u8>,
}

impl fmt::Debug for EncodedFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EncodedFrame")
            .field("key", &self.key)
            .field("pts_us", &self.pts_us)
            .field("len", &self.data.len())
            .finish()
    }
}

/// What capture and encoding aim for right now (set by rate control).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct CaptureTarget {
    /// Encoder bitrate in kbit/s.
    pub bitrate_kbps: u32,
    /// Frames per second.
    pub fps: u8,
    /// Picture scale in percent of the capped size.
    pub scale_pct: u8,
}
