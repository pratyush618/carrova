//! `cargo xtask screen-probe serve|view` (cargo feature `screen-probe`):
//! the two ends of `just e2e --screen`. Dev tooling only, never shipped:
//! no shipped binary may serve screen sessions headless, so the e2e uses
//! this instead of letting `carrova link serve` opt in.
//!
//! `serve` stands in for the app on the shared computer: it offers a
//! pair-only code, then hosts the supervisor with screen sessions on and a
//! fake capture (numbered VP8 frames, no screen needed), answering no asks.
//! Stdout lines: the ticket, the linked device's fingerprint, `ready`,
//! then `live <role>` / `ended <role> <reason>` per screen session.
//!
//! `view <device>` hosts the viewer's supervisor with a counting frame sink
//! that acks every frame `Decoded`, views `device` until the session ends
//! (or stops it after `--seconds`) and prints one JSON summary: counts,
//! order and the end reason, or `{"refused": …}`. Frames are never written
//! anywhere.

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use carrova_core::devices::KnownDevices;
use carrova_core::ecosystem::{
    FrameOutcome, FrameSink, NoFrames, PeerState, PresenceSource, ScreenEvent, ScreenSessionId,
    SupervisorConfig, SupervisorHandle, attach_or_start_with, offer_pairing,
};
use carrova_core::presence::Presence;
use carrova_core::{Cancel, Engine, Event, NullSink};
use carrova_crypto::identity::DeviceId;
use carrova_platform::fake::FakePlatform;
use carrova_platform::{Codec, Platform, ScreenLock, VideoConfig};
use serde_json::{Value, json};

/// How long the probe waits for the link (and the peer's policy).
const LINK_WAIT: Duration = Duration::from_secs(60);
/// How long the viewer waits for `Ended` after stopping the session.
const END_WAIT: Duration = Duration::from_secs(10);
/// One wait on the frame channel.
const SLICE: Duration = Duration::from_millis(20);

/// The two ends of the screen-session e2e.
#[derive(Debug, clap::Subcommand)]
pub(crate) enum ScreenProbeCmd {
    /// Offer a pair-only code, then share a fake screen (target side).
    Serve,
    /// View `device`'s screen and print a JSON summary (viewer side).
    View {
        /// The device to view (fingerprint or name).
        device: String,
        /// Stop the session after this long if the sharer has not.
        #[arg(long, default_value_t = 20)]
        seconds: u64,
    },
}

impl ScreenProbeCmd {
    pub(crate) fn run(self) -> Result<()> {
        match self {
            Self::Serve => serve(),
            Self::View { device, seconds } => view(&device, Duration::from_secs(seconds)),
        }
    }
}

/// Print one stdout line now (stdout is a file, not a terminal).
fn say(line: impl std::fmt::Display) {
    use std::io::Write as _;
    let mut out = std::io::stdout();
    // A failed write only means the harness is gone.
    let _ = writeln!(out, "{line}").and_then(|()| out.flush());
}

fn engine(platform: &Arc<dyn Platform>) -> Engine {
    Engine::new(Arc::clone(platform), Vec::new(), Arc::new(NullSink))
}

/// Host the supervisor here as the app does (screen sessions on); a
/// supervisor already running elsewhere would serve none.
fn host(engine: &Engine, frames: Arc<dyn FrameSink>) -> Result<SupervisorHandle> {
    let source = Arc::new(PresenceSource::new(Arc::clone(engine.platform())));
    let config = SupervisorConfig {
        screen_sessions: true,
        ..SupervisorConfig::default()
    };
    let handle = attach_or_start_with(engine.clone(), source, config, frames)?;
    if matches!(handle, SupervisorHandle::Remote(_)) {
        bail!("another process already hosts the link supervisor");
    }
    Ok(handle)
}

fn serve() -> Result<()> {
    let home = std::env::var_os("HOME").context("screen-probe needs $HOME")?;
    // The fake's layout under $HOME is the native one, so the real CLI
    // reaches this supervisor (`devices features`, `screen stop`).
    let fake = FakePlatform::with_home(home).with_device_name("screen-target");
    fake.set_screen_encoders(vec![Codec::Vp8]);
    fake.set_screen_lock(ScreenLock::Unlocked);
    let platform: Arc<dyn Platform> = Arc::new(fake);
    let record = offer_pairing(
        &engine(&platform),
        &Cancel::default(),
        |invite| say(invite.ticket),
        |_| true,
    )?;
    say(record.fingerprint());
    let handle = host(&engine(&platform), Arc::new(NoFrames))?;
    let _presence = Presence::start(&engine(&platform));
    let events = handle.subscribe()?;
    say("ready");
    for event in events {
        match event {
            Event::ScreenSession(ScreenEvent::Live { role, .. }) => say(format!("live {role:?}")),
            Event::ScreenSession(ScreenEvent::Ended { role, reason, .. }) => {
                say(format!("ended {role:?} {reason:?}"));
            }
            _ => {}
        }
    }
    Ok(())
}

/// What the viewer's sink saw, in order.
#[derive(Debug)]
enum Seen {
    Config(VideoConfig),
    Frame {
        id: ScreenSessionId,
        seq: u64,
        key: bool,
    },
}

/// Forwards to the probe's main thread (never blocks the link).
#[derive(Debug)]
struct ChannelSink(Sender<Seen>);

impl FrameSink for ChannelSink {
    fn config(&self, _: ScreenSessionId, config: &VideoConfig) {
        let _ = self.0.send(Seen::Config(config.clone()));
    }

    fn frame(&self, id: ScreenSessionId, seq: u64, key: bool, _: u64, _: &[u8]) {
        let _ = self.0.send(Seen::Frame { id, seq, key });
    }
}

/// Counts what a viewer received; the e2e asserts on its summary.
#[derive(Debug, Default)]
pub(crate) struct Tally {
    config: Option<VideoConfig>,
    frames: u64,
    keyframes: u64,
    last_seq: Option<u64>,
    /// Frames whose `seq` was not above the previous one.
    out_of_order: u64,
    /// Frames before any config.
    before_config: u64,
}

impl Tally {
    pub(crate) fn config(&mut self, config: VideoConfig) {
        self.config = Some(config);
    }

    pub(crate) fn frame(&mut self, seq: u64, key: bool) {
        self.frames += 1;
        self.keyframes += u64::from(key);
        self.out_of_order += u64::from(self.last_seq.is_some_and(|last| seq <= last));
        self.before_config += u64::from(self.config.is_none());
        self.last_seq = Some(seq);
    }

    pub(crate) fn summary(&self) -> Value {
        let config = self.config.as_ref();
        json!({
            "codec": config.map(|c| c.codec),
            "width": config.map(|c| c.size.w),
            "height": config.map(|c| c.size.h),
            "frames": self.frames,
            "keyframes": self.keyframes,
            "out_of_order": self.out_of_order,
            "before_config": self.before_config,
        })
    }
}

fn view(device: &str, seconds: Duration) -> Result<()> {
    let platform: Arc<dyn Platform> = Arc::from(carrova_platform::current());
    let device = KnownDevices::open(&*platform)?.resolve_id(&*platform, device)?;
    let (give, seen) = mpsc::channel();
    let handle = host(&engine(&platform), Arc::new(ChannelSink(give)))?;
    let _presence = Presence::start(&engine(&platform));
    let events = handle.subscribe()?;
    wait_ready(&handle, &device)?;
    let id = match handle.view_screen(&device) {
        Ok(id) => id,
        Err(e) => {
            say(json!({ "refused": e.to_string() }));
            return Ok(());
        }
    };
    let mut viewing = Viewing {
        handle: &handle,
        seen,
        events,
        tally: Tally::default(),
    };
    let mut ended = viewing.watch(Instant::now() + seconds)?;
    if ended.is_none() {
        handle.stop_screen(id)?;
        ended = viewing.watch(Instant::now() + END_WAIT)?;
    }
    let mut summary = viewing.tally.summary();
    summary["ended"] = ended.unwrap_or(Value::Null);
    say(summary);
    Ok(())
}

/// Wait until `device` is linked with its policy known.
fn wait_ready(handle: &SupervisorHandle, device: &DeviceId) -> Result<()> {
    let deadline = Instant::now() + LINK_WAIT;
    while Instant::now() < deadline {
        let ready = handle
            .status()?
            .iter()
            .any(|p| p.id == *device && p.state == PeerState::Linked && p.remote.is_some());
        if ready {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    bail!("the device never linked")
}

/// A viewed session: what the sink and the supervisor report.
struct Viewing<'a> {
    handle: &'a SupervisorHandle,
    seen: Receiver<Seen>,
    events: Receiver<Event>,
    tally: Tally,
}

impl Viewing<'_> {
    /// Count and ack frames until the session ends (its reason) or `until`
    /// passes (`None`).
    fn watch(&mut self, until: Instant) -> Result<Option<Value>> {
        while Instant::now() < until {
            match self.seen.recv_timeout(SLICE) {
                Ok(Seen::Config(config)) => self.tally.config(config),
                Ok(Seen::Frame { id, seq, key }) => {
                    self.tally.frame(seq, key);
                    // A frame of a session that just ended needs no answer.
                    let decoded = FrameOutcome::Decoded { decode_ms: 0 };
                    let _ = self.handle.frame_done(id, seq, decoded);
                }
                Err(_) => {}
            }
            for event in self.events.try_iter() {
                if let Event::ScreenSession(ScreenEvent::Ended { reason, .. }) = event {
                    return Ok(Some(serde_json::to_value(reason)?));
                }
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
#[path = "../tests/screen_probe/unit.rs"]
mod tests;
