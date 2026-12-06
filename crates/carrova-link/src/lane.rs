//! Lanes: typed bidirectional streams opened with a `LaneOpen` / `LaneReply` handshake.

use std::fmt;
use std::time::{Duration, Instant};

use carrova_transport::{Connection, Stream};
use serde::de::IgnoredAny;
use serde::de::value::{Error as ValueError, StrDeserializer};
use serde::{Deserialize, Serialize};

use crate::LinkError;

/// Lane protocol version this crate speaks.
const LANE_VERSION: u16 = 1;
/// How long an opener waits for the peer's verdict.
const REPLY_TIMEOUT: Duration = Duration::from_secs(10);
/// Longest the acceptor waits for a lane's first frame (also capped by what is
/// left of the caller's accept timeout).
const OPEN_TIMEOUT: Duration = Duration::from_secs(3);

/// How long a lane protocol waits for the peer's next frame or bytes.
pub(crate) const FRAME_TIMEOUT: Duration = Duration::from_secs(30);

/// Send priority of `Input` lanes: remote input goes first.
pub const PRIORITY_INPUT: i32 = 3;
/// Send priority of `Screen` lanes: session control beats video.
pub const PRIORITY_SCREEN: i32 = 2;
/// Send priority of `Video` lanes: frames beat bulk lanes (files), which
/// keep the default 0.
pub const PRIORITY_VIDEO: i32 = 1;

/// The send priority both ends give a lane of `kind`.
const fn priority(kind: LaneKind) -> i32 {
    match kind {
        LaneKind::Input => PRIORITY_INPUT,
        LaneKind::Screen => PRIORITY_SCREEN,
        LaneKind::Video => PRIORITY_VIDEO,
        _ => 0,
    }
}

/// What a lane carries.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum LaneKind {
    /// Policy documents.
    Policy,
    /// Clipboard items.
    Clipboard,
    /// File offers and bytes.
    File,
    /// URL handoff.
    Handoff,
    /// Ring requests.
    Ring,
    /// Round-trip probe.
    Ping,
    /// Phone notifications and actions on them.
    Notify,
    /// SMS threads, messages and sends.
    Messages,
    /// Call state and call actions.
    Calls,
    /// Screen session control: requests, answers, pause, stop, feedback.
    Screen,
    /// Encoded video of one screen session (opened with its session id).
    Video,
    /// Remote input of one screen session (opened with its session id).
    Input,
}

/// One approved screen session, drawn by the device being seen; binds the
/// session's `Video` and `Input` lanes to it. A CBOR byte string on the wire;
/// its `Debug` never shows the bytes.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SessionId(#[serde(with = "serde_bytes")] pub [u8; 16]);

impl fmt::Debug for SessionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SessionId(..)")
    }
}

/// First frame on a lane.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub struct LaneOpen {
    /// What the lane carries.
    pub kind: LaneKind,
    /// Lane protocol version (1).
    pub version: u16,
    /// The screen session this lane belongs to; absent on every other lane
    /// (and from peers that predate it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<SessionId>,
}

/// Why a lane was refused.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum RefuseReason {
    /// Unknown lane kind or version.
    Unknown,
    /// The feature is off for this link.
    NotAllowed,
    /// Too many lanes of this kind right now.
    Busy,
}

/// The acceptor's answer to a `LaneOpen`.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum LaneReply {
    /// The lane is open.
    Accepted,
    /// The lane was refused.
    Refused(RefuseReason),
}

/// Local policy, consulted before anything past `LaneOpen` is read.
pub trait LaneGate {
    /// Whether a lane of `kind`, bound to `session` if any, may open now.
    fn admit(&self, kind: LaneKind, session: Option<SessionId>) -> Result<(), RefuseReason>;
}

/// A value from a peer that may be newer: `None` when it is not the type
/// this version knows, so it can be refused or skipped instead of failing.
#[derive(Deserialize)]
#[serde(untagged)]
pub(crate) enum Lenient<T> {
    Known(T),
    Other(IgnoredAny),
}

impl<T> Lenient<T> {
    pub(crate) fn known(self) -> Option<T> {
        match self {
            Self::Known(v) => Some(v),
            Self::Other(_) => None,
        }
    }
}

/// A `LaneOpen` as decoded from a peer that may be newer.
#[derive(Deserialize)]
struct WireOpen {
    kind: Lenient<String>,
    version: Lenient<u64>,
    #[serde(default)]
    session: Option<Lenient<SessionId>>,
}

impl WireOpen {
    /// The lane's kind and session; `None` when this version does not know
    /// the kind or version, or the session is malformed.
    fn known(self) -> Option<(LaneKind, Option<SessionId>)> {
        if self.version.known() != Some(u64::from(LANE_VERSION)) {
            return None;
        }
        // Reuses `LaneKind`'s own decoding, so the names cannot drift.
        let kind = self.kind.known()?;
        let kind = LaneKind::deserialize(StrDeserializer::<ValueError>::new(&kind)).ok()?;
        let session = match self.session {
            None => None,
            Some(session) => Some(session.known()?),
        };
        Some((kind, session))
    }
}

/// Open a lane of `kind` and wait for the peer to accept it.
pub fn open_lane(conn: &Connection, kind: LaneKind) -> Result<Stream, LinkError> {
    open(conn, kind, None)
}

/// Open a lane of `kind` bound to screen `session` and wait for the peer to
/// accept it.
pub fn open_lane_for(
    conn: &Connection,
    kind: LaneKind,
    session: SessionId,
) -> Result<Stream, LinkError> {
    open(conn, kind, Some(session))
}

fn open(
    conn: &Connection,
    kind: LaneKind,
    session: Option<SessionId>,
) -> Result<Stream, LinkError> {
    let mut stream = conn.open_stream()?;
    stream.set_priority(priority(kind))?;
    stream.send(&LaneOpen {
        kind,
        version: LANE_VERSION,
        session,
    })?;
    match stream.recv(REPLY_TIMEOUT)? {
        LaneReply::Accepted => Ok(stream),
        LaneReply::Refused(reason) => Err(LinkError::Refused(reason)),
    }
}

/// Accept the next lane, waiting up to `timeout` for it to appear; returns
/// its kind, its screen session (if it was opened with one) and the stream.
/// An unknown kind or version, a malformed session, or a `gate` refusal is
/// answered with `Refused` and returned as [`LinkError::Refused`]; the
/// connection stays up.
pub fn accept_lane(
    conn: &Connection,
    gate: &dyn LaneGate,
    timeout: Duration,
) -> Result<(LaneKind, Option<SessionId>, Stream), LinkError> {
    let start = Instant::now();
    let mut stream = conn.accept_stream(timeout)?;
    let first_frame = OPEN_TIMEOUT.min(timeout.saturating_sub(start.elapsed()));
    let open: WireOpen = stream.recv(first_frame)?;
    let verdict = open
        .known()
        .ok_or(RefuseReason::Unknown)
        .and_then(|(kind, session)| gate.admit(kind, session).map(|()| (kind, session)));
    match verdict {
        Ok((kind, session)) => {
            stream.set_priority(priority(kind))?;
            stream.send(&LaneReply::Accepted)?;
            Ok((kind, session, stream))
        }
        Err(reason) => {
            stream.send(&LaneReply::Refused(reason))?;
            stream.finish()?;
            Err(LinkError::Refused(reason))
        }
    }
}
