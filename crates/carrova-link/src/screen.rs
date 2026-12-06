//! Screen session control on a `Screen` lane.
//!
//! Wire (opener = requester), frames are length + CBOR [`ScreenMsg`] both
//! ways: `Request`, then the target's `Answer`; on `Accept` the session runs
//! (`Video` and `Input` lanes opened with its [`SessionId`]) until either
//! side sends `Stop` or the lane drops. Messages this version does not know
//! (from a newer peer) are skipped. Who may ask whom is the core's policy.

use std::time::{Duration, Instant};

use carrova_platform::{Codec, Size};
use carrova_transport::Stream;
use serde::{Deserialize, Serialize};

use crate::LinkError;
use crate::lane::{Lenient, SessionId};

/// What a session lets the viewer do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum SessionKind {
    /// See the screen.
    View,
    /// See the screen and control it.
    Control,
    /// Use this device's keyboard and mouse on the other one.
    Kvm,
    /// Use the phone as the computer's touchpad.
    Touchpad,
    /// A kind sent by a newer peer.
    #[serde(other)]
    Unknown,
}

/// One message on a `Screen` lane.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScreenMsg {
    /// Ask for a session.
    Request {
        /// What the session is for.
        kind: SessionKind,
        /// The requester shares its own screen (the receiver views).
        push: bool,
        /// Codecs the requester can decode (or, pushing, encode).
        codecs: Vec<Codec>,
        /// Largest picture the requester wants.
        max_size: Option<Size>,
    },
    /// The answer to `Request`.
    Answer(ScreenAnswer),
    /// The sharer stopped sending frames for a while.
    Paused {
        /// Why.
        reason: PauseReason,
    },
    /// Frames flow again after `Paused`.
    Resumed,
    /// The viewer asks to take control.
    ControlAsk,
    /// Control was granted.
    ControlGranted,
    /// The sharer took control back.
    ControlTaken,
    /// The session ends.
    Stop {
        /// Why.
        reason: StopReason,
    },
    /// The viewer needs a keyframe; `failed` names a frame it could not decode.
    Keyframe {
        /// Sequence number of the frame that failed, if one did.
        failed: Option<u64>,
    },
    /// The viewer decoded (or discarded) frame `seq`.
    Ack {
        /// Its sequence number.
        seq: u64,
    },
    /// The viewer's periodic report for rate control.
    Feedback {
        /// Round-trip time.
        rtt_ms: u32,
        /// Mean decode time.
        decode_ms: u32,
        /// Frames dropped since the last report.
        dropped: u32,
    },
    /// The pointer left the shared screen at an edge.
    Leave {
        /// Where it left, in screen pixels.
        pos: (u16, u16),
    },
    /// Nothing else to say; keeps the lane alive.
    Heartbeat,
    /// The sharer lowered the picture's quality (`slow`) or brought it
    /// back, for the viewer's "slow network" note.
    Quality {
        /// Quality is lowered.
        slow: bool,
    },
}

/// The target's answer to a session request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScreenAnswer {
    /// Yes: the session runs under `session`.
    Accept {
        /// The session's id, drawn by the target.
        session: SessionId,
        /// The codec the frames come in; `None` when the requester is the sharer.
        codec: Option<Codec>,
        /// Codecs the target can encode (or decode, for a push).
        codecs: Vec<Codec>,
        /// Largest picture the target wants.
        max_size: Option<Size>,
    },
    /// The user said no.
    Decline,
    /// Nobody answered in time.
    Expired,
    /// A session is already live.
    Busy,
    /// This device cannot share or view a screen.
    Unsupported,
    /// The OS needs a permission granted first.
    NeedsSetup,
}

/// Why a sharer paused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(rename = "ScreenPauseReason"))]
pub enum PauseReason {
    /// The sharing device is locked.
    Locked,
    /// Protected content is on screen.
    Protected,
    /// A reason sent by a newer peer.
    #[serde(other)]
    Unknown,
}

/// Why a session ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum StopReason {
    /// Either user stopped it.
    User,
    /// A policy change ended it.
    Policy,
    /// The sharing device locked.
    Locked,
    /// The peer broke the protocol.
    Protocol,
    /// The other side cannot do what was asked.
    Unsupported,
    /// The OS refused to capture.
    OsDenied,
    /// The OS ended the capture.
    OsEnded,
    /// The app quit.
    Quit,
    /// A reason sent by a newer peer.
    #[serde(other)]
    Unknown,
}

/// Send `msg` on a `Screen` lane.
pub fn send_screen(stream: &mut Stream, msg: &ScreenMsg) -> Result<(), LinkError> {
    Ok(stream.send(msg)?)
}

/// Receive the next message this version knows, waiting at most `t` in all;
/// unknown messages from a newer peer are skipped.
pub fn recv_screen(stream: &mut Stream, t: Duration) -> Result<ScreenMsg, LinkError> {
    let deadline = Instant::now() + t;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if let Some(msg) = stream.recv::<Lenient<ScreenMsg>>(left)?.known() {
            return Ok(msg);
        }
    }
}

/// The codec to use: the first of `[H264, Vp8]` the sharer can encode and
/// the viewer can decode (never [`Codec::Unknown`]).
#[must_use]
pub fn pick_codec(encodable: &[Codec], decodable: &[Codec]) -> Option<Codec> {
    [Codec::H264, Codec::Vp8]
        .into_iter()
        .find(|c| encodable.contains(c) && decodable.contains(c))
}
