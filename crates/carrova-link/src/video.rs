//! Encoded video of one screen session on a `Video` lane.
//!
//! Wire (opener = sharer, lane opened with the session's id), one way:
//! `VideoMsg::Config` before the first frame and after any change, then per
//! frame `VideoMsg::Frame(FrameHeader)` (length + CBOR) followed by `len`
//! raw bytes (`len` ≤ [`MAX_VIDEO_FRAME`]). The viewer answers each frame on
//! the `Screen` lane (`Ack`, or `Keyframe { failed }`); the sharer keeps at
//! most a few frames unanswered ([`Credits`]).

use std::collections::VecDeque;
use std::fmt;
use std::time::Duration;

use carrova_platform::{EncodedFrame, VideoConfig};
use carrova_transport::Stream;
use serde::{Deserialize, Serialize};

use crate::LinkError;
use crate::lane::FRAME_TIMEOUT;

/// Largest encoded frame on the wire (4 MiB).
pub const MAX_VIDEO_FRAME: u32 = 4 * 1024 * 1024;

/// What precedes a frame's raw bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrameHeader {
    /// Frame sequence number, counting up from 1 within the session.
    pub seq: u64,
    /// Presentation time in microseconds.
    pub pts_us: u64,
    /// Whether it is a keyframe.
    pub key: bool,
    /// Bytes that follow.
    pub len: u32,
}

/// A control frame on a `Video` lane.
#[derive(Serialize, Deserialize)]
enum VideoMsg {
    Config(VideoConfig),
    Frame(FrameHeader),
}

/// What a `Video` lane delivered.
#[derive(Clone, PartialEq, Eq)]
pub enum VideoItem {
    /// The frames that follow use this config.
    Config(VideoConfig),
    /// One frame and its bytes.
    Frame(FrameHeader, Vec<u8>),
}

impl fmt::Debug for VideoItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Config(config) => f.debug_tuple("Config").field(config).finish(),
            Self::Frame(header, _) => f.debug_tuple("Frame").field(header).finish(),
        }
    }
}

/// Send the config the next frames use.
pub fn send_config(stream: &mut Stream, config: &VideoConfig) -> Result<(), LinkError> {
    Ok(stream.send(&VideoMsg::Config(config.clone()))?)
}

/// Send `frame` as number `seq`; one over [`MAX_VIDEO_FRAME`] is refused
/// with [`LinkError::TooBig`] before anything is sent.
pub fn send_frame(stream: &mut Stream, seq: u64, frame: &EncodedFrame) -> Result<(), LinkError> {
    let len = u32::try_from(frame.data.len())
        .ok()
        .filter(|&len| len <= MAX_VIDEO_FRAME)
        .ok_or(LinkError::TooBig {
            len: frame.data.len(),
            max: MAX_VIDEO_FRAME as usize,
        })?;
    stream.send(&VideoMsg::Frame(FrameHeader {
        seq,
        pts_us: frame.pts_us,
        key: frame.key,
        len,
    }))?;
    Ok(stream.write_all(&frame.data, FRAME_TIMEOUT)?)
}

/// Receive the next config or frame, waiting at most `t` for it to start.
/// A frame over [`MAX_VIDEO_FRAME`] is [`LinkError::TooBig`], returned
/// before its bytes are read: the lane is then unusable, drop it.
pub fn recv_video(stream: &mut Stream, t: Duration) -> Result<VideoItem, LinkError> {
    match stream.recv(t)? {
        VideoMsg::Config(config) => Ok(VideoItem::Config(config)),
        VideoMsg::Frame(header) => {
            if header.len > MAX_VIDEO_FRAME {
                return Err(LinkError::TooBig {
                    len: header.len as usize,
                    max: MAX_VIDEO_FRAME as usize,
                });
            }
            let mut data = vec![0; header.len as usize];
            stream.read_exact(&mut data, FRAME_TIMEOUT)?;
            Ok(VideoItem::Frame(header, data))
        }
    }
}

/// The sharer's frames in flight: at most `max` sent and not yet answered
/// by the viewer.
#[derive(Debug)]
pub struct Credits {
    max: usize,
    unanswered: VecDeque<u64>,
}

impl Credits {
    /// No frame in flight, room for `max`.
    #[must_use]
    pub fn new(max: usize) -> Self {
        Self {
            max,
            unanswered: VecDeque::with_capacity(max),
        }
    }

    /// Take a credit to send frame `seq`; `false` when `max` are in flight
    /// (skip this capture) or `seq` already is.
    pub fn try_take(&mut self, seq: u64) -> bool {
        let free = self.unanswered.len() < self.max && !self.unanswered.contains(&seq);
        if free {
            self.unanswered.push_back(seq);
        }
        free
    }

    /// The viewer answered frame `seq` (acked it or reported it failed);
    /// `false` for a frame not in flight (unknown or answered before).
    pub fn answer(&mut self, seq: u64) -> bool {
        let found = self.unanswered.iter().position(|&s| s == seq);
        found.is_some_and(|i| self.unanswered.remove(i).is_some())
    }

    /// Frames sent and not yet answered.
    #[must_use]
    pub fn in_flight(&self) -> usize {
        self.unanswered.len()
    }
}
