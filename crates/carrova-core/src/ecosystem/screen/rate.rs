//! Adaptive quality on the sharer (spec "Media and performance budgets"):
//! once a second, from the send backlog and the round-trip time, lower or
//! raise what the capture aims for. Quality drops before frames: bitrate
//! first, then (under 1 Mbit/s) resolution, then frame rate; recovery
//! undoes them in the opposite order.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use carrova_platform::CaptureTarget;

/// Where every session starts: 4 Mbit/s, 30 fps, full size.
pub(super) const START: CaptureTarget = CaptureTarget {
    bitrate_kbps: 4000,
    fps: 30,
    scale_pct: 100,
};
const MIN_KBPS: u32 = 500;
const MAX_KBPS: u32 = 12_000;
/// Under this bitrate resolution and frame rate drop too.
const LOW_KBPS: u32 = 1000;
const LOW_SCALE_PCT: u8 = 75;
const LOW_FPS: u8 = 15;
/// How long the link must stay clear before each 10 % raise.
const CLEAR: Duration = Duration::from_secs(5);
/// How far back the round-trip minimum reaches.
const RTT_WINDOW: Duration = Duration::from_secs(10);
/// The smallest round-trip base a doubling is judged against: a few ms of
/// LAN jitter is no congestion.
const RTT_FLOOR_MS: u32 = 10;

/// The sharer's rate control for one session.
#[derive(Debug)]
pub(crate) struct RateController {
    start: CaptureTarget,
    now: CaptureTarget,
    /// Since when no congestion was seen (or the last raise).
    clear_since: Instant,
    /// Recent round-trip times, oldest first.
    rtts: VecDeque<(Instant, u32)>,
}

impl RateController {
    /// Aim at `start` from `now` on.
    pub(crate) fn new(start: CaptureTarget, now: Instant) -> Self {
        Self {
            start,
            now: start,
            clear_since: now,
            rtts: VecDeque::new(),
        }
    }

    /// One second's verdict: `backlog` frames unanswered, `rtt_ms` the
    /// latest round trip. Returns the target from now on.
    pub(crate) fn tick(&mut self, backlog: usize, rtt_ms: u32, now: Instant) -> CaptureTarget {
        self.rtts
            .retain(|&(at, _)| now.duration_since(at) < RTT_WINDOW);
        self.rtts.push_back((now, rtt_ms));
        let base = self.rtts.iter().map(|&(_, r)| r).min().unwrap_or(rtt_ms);
        let congested = backlog > 1 || rtt_ms >= 2 * base.max(RTT_FLOOR_MS);
        if congested {
            self.clear_since = now;
            self.lower();
        } else if now.duration_since(self.clear_since) >= CLEAR {
            self.clear_since = now;
            self.raise();
        }
        self.now
    }

    /// Whether quality is below the start ("Lower quality · slow network").
    pub(crate) fn slow(&self) -> bool {
        self.now.bitrate_kbps < self.start.bitrate_kbps
    }

    fn lower(&mut self) {
        let t = &mut self.now;
        t.bitrate_kbps = (t.bitrate_kbps / 2).max(MIN_KBPS);
        if t.bitrate_kbps < LOW_KBPS {
            if t.scale_pct > LOW_SCALE_PCT {
                t.scale_pct = LOW_SCALE_PCT;
            } else if t.fps > LOW_FPS {
                t.fps = LOW_FPS;
            }
        }
    }

    fn raise(&mut self) {
        let (start, t) = (self.start, &mut self.now);
        t.bitrate_kbps = (t.bitrate_kbps * 11 / 10).min(MAX_KBPS);
        if t.bitrate_kbps >= LOW_KBPS {
            if t.fps < start.fps {
                t.fps = start.fps;
            } else if t.scale_pct < start.scale_pct {
                t.scale_pct = start.scale_pct;
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/ecosystem/screen/rate/unit.rs"]
mod tests;
