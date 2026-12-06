//! A live session's frames. The sharer opens the `Video` lane, sends the
//! config and then frames, pulling one only when a credit is free (at most
//! two unanswered: a stalled viewer makes it skip at capture) and its frame
//! interval passed; it adapts quality once a second ([`RateController`]).
//! The viewer hands config and frames to the front-end's [`FrameSink`] and
//! answers each frame on the `Screen` lane once the front-end reports it
//! ([`Viewing`]).
//!
//! Never logs frames or session ids.

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use carrova_crypto::identity::DeviceId;
use carrova_link::{
    Credits, LaneKind, LinkError, PauseReason, RefuseReason, ScreenMsg, SessionId, StopReason,
    VideoItem, open_lane_for, recv_video, send_config, send_frame,
};
use carrova_platform::{CaptureTarget, ScreenCapture, VideoConfig};
use carrova_transport::{Stream, TransportError};
use serde::{Deserialize, Serialize};

use super::lock::LockWatch;
use super::rate::{RateController, START};
use super::table::{Role, ScreenSessionId};
use super::{ScreenEvent, capture_failed};
use crate::ecosystem::supervisor::Shared;
use crate::error::Result;
use crate::session::Event;

/// Frames sent and not yet answered, at most.
const IN_FLIGHT: usize = 2;
/// Frames handed to the front-end and not yet decoded, at most.
const UNDECODED: usize = 2;
/// Fewest time between two keyframe asks of the viewer.
const KEY_ASK_GAP: Duration = Duration::from_secs(1);
/// How often rate control runs and the viewer reports.
pub(super) const SECOND: Duration = Duration::from_secs(1);
/// Longest the sharer's wait on the `Screen` lane, between checks.
const SLICE: Duration = Duration::from_millis(50);
/// How long the sharer keeps trying the `Video` lane while the viewer
/// is not live yet (its answer and the lane race).
const OPEN_WAIT: Duration = Duration::from_secs(3);
const OPEN_RETRY: Duration = Duration::from_millis(20);

/// Where a viewing front-end gets its frames; called from the session's
/// lane thread, so it must not block.
pub trait FrameSink: Send + Sync {
    /// Frames of session `id` from now on use `config` (before the first
    /// one and after each change).
    fn config(&self, id: ScreenSessionId, config: &VideoConfig);

    /// Frame `seq` of session `id` to decode; answer it with
    /// [`crate::ecosystem::Supervisor::frame_done`].
    fn frame(&self, id: ScreenSessionId, seq: u64, key: bool, pts_us: u64, data: &[u8]);
}

/// A [`FrameSink`] that drops everything (no front-end shows frames).
#[derive(Debug, Clone, Copy, Default)]
pub struct NoFrames;

impl FrameSink for NoFrames {
    fn config(&self, _: ScreenSessionId, _: &VideoConfig) {}

    fn frame(&self, _: ScreenSessionId, _: u64, _: bool, _: u64, _: &[u8]) {}
}

/// What became of a frame the front-end was handed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FrameOutcome {
    /// Shown, after `decode_ms` of decoding.
    Decoded { decode_ms: u32 },
    /// The decoder failed on it (a keyframe is asked for).
    Failed,
    /// Dropped undecoded (a hidden viewer, a full queue);
    /// `awaiting_key`: the decoder waits for a keyframe to go on.
    Discarded { awaiting_key: bool },
}

/// The viewer's book of one session's frames: what the front-end still
/// decodes and the answers due on the `Screen` lane.
#[derive(Debug, Default)]
pub(super) struct Viewing {
    /// Handed to the front-end, not yet done; oldest first.
    undecoded: VecDeque<u64>,
    /// Answers for the `Screen` lane, oldest first.
    outbox: Vec<ScreenMsg>,
    last_key_ask: Option<Instant>,
    /// Since the last report.
    decode_ms: u64,
    decoded: u32,
    dropped: u32,
}

impl Viewing {
    /// Frame `seq` goes to the front-end; with two already waiting, the
    /// oldest is given up (and acked).
    pub(super) fn arrived(&mut self, seq: u64) {
        if self.undecoded.len() >= UNDECODED
            && let Some(oldest) = self.undecoded.pop_front()
        {
            self.dropped += 1;
            self.outbox.push(ScreenMsg::Ack { seq: oldest });
        }
        self.undecoded.push_back(seq);
    }

    /// The front-end is done with frame `seq`: answer it (a frame given up
    /// or never handed out is ignored).
    pub(super) fn done(&mut self, seq: u64, outcome: FrameOutcome, now: Instant) {
        let Some(at) = self.undecoded.iter().position(|&s| s == seq) else {
            return;
        };
        self.undecoded.remove(at);
        let answer = match outcome {
            FrameOutcome::Decoded { decode_ms } => {
                self.decoded += 1;
                self.decode_ms += u64::from(decode_ms);
                ScreenMsg::Ack { seq }
            }
            FrameOutcome::Discarded { awaiting_key } => {
                self.dropped += 1;
                self.outbox.push(ScreenMsg::Ack { seq });
                if awaiting_key && self.may_ask_key(now) {
                    self.outbox.push(ScreenMsg::Keyframe { failed: None });
                }
                return;
            }
            FrameOutcome::Failed => {
                self.dropped += 1;
                // Asked within the second: only the credit goes back.
                if self.may_ask_key(now) {
                    ScreenMsg::Keyframe { failed: Some(seq) }
                } else {
                    ScreenMsg::Ack { seq }
                }
            }
        };
        self.outbox.push(answer);
    }

    /// Whether a keyframe may be asked now (at most one a second); if so,
    /// it counts as asked.
    fn may_ask_key(&mut self, now: Instant) -> bool {
        let may = self
            .last_key_ask
            .is_none_or(|at| now.duration_since(at) >= KEY_ASK_GAP);
        if may {
            self.last_key_ask = Some(now);
        }
        may
    }

    /// The answers due, oldest first.
    pub(super) fn take_outbox(&mut self) -> Vec<ScreenMsg> {
        std::mem::take(&mut self.outbox)
    }

    /// The report for the last second; starts the next one.
    pub(super) fn feedback(&mut self) -> ScreenMsg {
        let mean = self.decode_ms / u64::from(self.decoded.max(1));
        let report = ScreenMsg::Feedback {
            // The sharer times its own frames from send to answer.
            rtt_ms: 0,
            decode_ms: u32::try_from(mean).unwrap_or(u32::MAX),
            dropped: self.dropped,
        };
        (self.decode_ms, self.decoded, self.dropped) = (0, 0, 0);
        report
    }
}

/// Receive the frames of the session `session` names on a `Video` lane
/// its sharer opened (the gate admitted it), until either ends.
pub(crate) fn receive(
    shared: &Shared,
    generation: u64,
    session: Option<SessionId>,
    mut stream: Stream,
) -> Result<()> {
    let screens = &shared.screens;
    let Some(id) = session.and_then(|s| screens.for_video(generation, s, Role::Sharer)) else {
        return Ok(());
    };
    while screens.running(id) {
        match recv_video(&mut stream, SLICE) {
            Ok(VideoItem::Config(config)) => {
                shared.frames.config(id, &config);
                let size = config.size;
                shared.emit(Event::ScreenSession(ScreenEvent::Resized { id, size }));
            }
            Ok(VideoItem::Frame(header, data)) => {
                screens.viewing(id, |v| v.arrived(header.seq));
                let (seq, key, pts_us) = (header.seq, header.key, header.pts_us);
                shared.frames.frame(id, seq, key, pts_us, &data);
            }
            Err(LinkError::Transport(TransportError::Timeout)) => {}
            // The sharer went away: its `Screen` lane says why.
            Err(LinkError::Transport(_)) => return Ok(()),
            Err(e) => {
                screens.stop(id, StopReason::Protocol);
                return Err(e.into());
            }
        }
    }
    Ok(())
}

/// The sharer's `Video` lane.
enum Lane {
    /// Being opened on its own thread.
    Opening(Receiver<Stream>),
    Open(Stream),
}

/// The sharer's side of a session's frames.
pub(super) struct Sending {
    shared: Arc<Shared>,
    id: ScreenSessionId,
    capture: Box<dyn ScreenCapture>,
    lane: Lane,
    credits: Credits,
    /// The last frame's number.
    seq: u64,
    /// When each unanswered frame went out.
    sent: VecDeque<(u64, Instant)>,
    /// The config the viewer has.
    config: Option<VideoConfig>,
    rate: RateController,
    target: CaptureTarget,
    rtt_ms: u32,
    next_frame: Instant,
    next_tick: Instant,
    /// Messages for the viewer on the `Screen` lane, oldest first.
    outbox: Vec<ScreenMsg>,
    lock: LockWatch,
}

/// The session a [`Sending`] serves.
pub(super) struct Session {
    pub(super) id: ScreenSessionId,
    pub(super) device: DeviceId,
    pub(super) generation: u64,
    pub(super) session: SessionId,
}

impl Sending {
    /// Start sending `capture` for `session`: its `Video` lane opens in
    /// the background.
    pub(super) fn start(
        shared: &Arc<Shared>,
        session: &Session,
        capture: Box<dyn ScreenCapture>,
    ) -> Result<Self> {
        let (tx, rx) = mpsc::sync_channel(1);
        let opener = Arc::clone(shared);
        let (id, device, generation, wire) = (
            session.id,
            session.device,
            session.generation,
            session.session,
        );
        shared.spawn("carrova-screen-video", move || {
            if let Some(stream) = open(&opener, id, device, generation, wire) {
                let _ = tx.send(stream);
            }
        })?;
        let now = Instant::now();
        Ok(Self {
            shared: Arc::clone(shared),
            id,
            capture,
            lane: Lane::Opening(rx),
            credits: Credits::new(IN_FLIGHT),
            seq: 0,
            sent: VecDeque::new(),
            config: None,
            rate: RateController::new(START, now),
            target: START,
            rtt_ms: 0,
            next_frame: now,
            next_tick: now + SECOND,
            outbox: Vec::new(),
            lock: LockWatch::new(now),
        })
    }

    /// How long the `Screen` lane may be waited on before the next frame
    /// or rate tick is due.
    pub(super) fn wait(&self, now: Instant) -> Duration {
        if self.lock.locked() {
            // Nothing to send until the next lock poll.
            return SLICE;
        }
        let mut due = self.next_tick;
        if matches!(self.lane, Lane::Open(_)) && self.credits.in_flight() < IN_FLIGHT {
            due = due.min(self.next_frame);
        }
        due.saturating_duration_since(now)
            .clamp(Duration::from_millis(1), SLICE)
    }

    /// Take the viewer's message on the `Screen` lane.
    pub(super) fn heard(&mut self, msg: &ScreenMsg, now: Instant) {
        match *msg {
            ScreenMsg::Ack { seq } => self.answered(seq, now),
            ScreenMsg::Keyframe { failed } => {
                if let Some(seq) = failed {
                    self.answered(seq, now);
                }
                self.capture.keyframe();
            }
            // The send-to-answer time already covers the viewer's decode.
            _ => {}
        }
    }

    fn answered(&mut self, seq: u64, now: Instant) {
        if !self.credits.answer(seq) {
            return;
        }
        if let Some(at) = self.sent.iter().position(|&(s, _)| s == seq)
            && let Some((_, sent)) = self.sent.remove(at)
        {
            let rtt = now.duration_since(sent).as_millis();
            self.rtt_ms = u32::try_from(rtt).unwrap_or(u32::MAX);
        }
    }

    /// Adapt quality and send a frame when due; why the session ends, if
    /// sending ended it.
    pub(super) fn pump(&mut self, now: Instant) -> Option<StopReason> {
        if let Some(locked) = self.lock.poll(&**self.shared.platform(), now) {
            self.locked(locked);
        }
        if self.lock.locked() {
            return None;
        }
        if let Lane::Opening(rx) = &self.lane {
            match rx.try_recv() {
                Ok(stream) => self.lane = Lane::Open(stream),
                Err(TryRecvError::Empty) => return None,
                // It could not open: the viewer cannot get frames.
                Err(TryRecvError::Disconnected) => return Some(StopReason::Protocol),
            }
        }
        if now >= self.next_tick {
            self.next_tick = now + SECOND;
            self.tick(now);
        }
        if now < self.next_frame || self.credits.in_flight() >= IN_FLIGHT {
            return None;
        }
        self.next_frame = now + Duration::from_secs(1) / u32::from(self.target.fps.max(1));
        self.send(now).err()
    }

    /// This screen locked (pause) or unlocked (resume with a keyframe).
    fn locked(&mut self, locked: bool) {
        tracing::debug!(locked, "screen share lock state");
        self.shared.screens.set_paused(self.id, locked);
        let (msg, event) = if locked {
            let reason = PauseReason::Locked;
            let event = ScreenEvent::Paused {
                id: self.id,
                reason,
            };
            (ScreenMsg::Paused { reason }, event)
        } else {
            self.capture.keyframe();
            (ScreenMsg::Resumed, ScreenEvent::Resumed { id: self.id })
        };
        self.outbox.push(msg);
        self.shared.emit(Event::ScreenSession(event));
    }

    fn tick(&mut self, now: Instant) {
        let slow = self.rate.slow();
        let target = self.rate.tick(self.credits.in_flight(), self.rtt_ms, now);
        if target != self.target {
            tracing::debug!(
                bitrate = target.bitrate_kbps,
                fps = target.fps,
                scale = target.scale_pct,
                "screen quality"
            );
            self.target = target;
            self.capture.set_target(target);
        }
        let now_slow = self.rate.slow();
        if now_slow != slow {
            let event = ScreenEvent::Quality {
                id: self.id,
                slow: now_slow,
            };
            self.shared.emit(Event::ScreenSession(event));
            self.outbox.push(ScreenMsg::Quality { slow: now_slow });
        }
    }

    /// The messages due for the viewer, oldest first.
    pub(super) fn take_outbox(&mut self) -> Vec<ScreenMsg> {
        std::mem::take(&mut self.outbox)
    }

    /// Pull the newest frame and send it (its config first if changed).
    fn send(&mut self, now: Instant) -> std::result::Result<(), StopReason> {
        let Lane::Open(stream) = &mut self.lane else {
            return Ok(());
        };
        let frame = match self.capture.next_frame(Duration::ZERO) {
            Ok(Some(frame)) => frame,
            // Nothing new on screen.
            Ok(None) => return Ok(()),
            Err(e) => return Err(capture_failed(&e)),
        };
        let config = self.capture.config();
        if self.config.as_ref() != Some(&config) {
            send_config(stream, &config).map_err(|_| StopReason::Quit)?;
            self.config = Some(config);
        }
        self.seq += 1;
        self.credits.try_take(self.seq);
        match send_frame(stream, self.seq, &frame) {
            Ok(()) => {
                self.sent.push_back((self.seq, now));
                Ok(())
            }
            // Too big to send: skip it, the next one must stand alone.
            Err(LinkError::TooBig { .. }) => {
                self.credits.answer(self.seq);
                self.capture.keyframe();
                Ok(())
            }
            Err(_) => Err(StopReason::Quit),
        }
    }
}

/// Open session `wire`'s `Video` lane to `device`; `None` once the link
/// or the session is gone, or the viewer refuses it for longer than
/// [`OPEN_WAIT`].
fn open(
    shared: &Shared,
    id: ScreenSessionId,
    device: DeviceId,
    generation: u64,
    wire: SessionId,
) -> Option<Stream> {
    let until = Instant::now() + OPEN_WAIT;
    loop {
        let conn = shared.with_link(&device, generation, |l| Arc::clone(&l.conn))?;
        match open_lane_for(&conn, LaneKind::Video, wire) {
            Ok(stream) => return Some(stream),
            Err(LinkError::Refused(RefuseReason::NotAllowed))
                if Instant::now() < until && shared.screens.running(id) =>
            {
                thread::sleep(OPEN_RETRY);
            }
            Err(e) => {
                tracing::debug!(error = %e, "screen video lane did not open");
                return None;
            }
        }
    }
}
