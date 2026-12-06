use std::time::{Duration, Instant};

use carrova_platform::CaptureTarget;

use super::{RateController, START};

const SEC: Duration = Duration::from_secs(1);

/// A controller at the start target and the clock it ticks on.
fn controller() -> (RateController, Instant) {
    let now = Instant::now();
    (RateController::new(START, now), now)
}

fn target(bitrate_kbps: u32, fps: u8, scale_pct: u8) -> CaptureTarget {
    CaptureTarget {
        bitrate_kbps,
        fps,
        scale_pct,
    }
}

#[test]
fn backlog_halves_bitrate() {
    let (mut rate, now) = controller();

    assert_eq!(rate.tick(2, 5, now + SEC), target(2000, 30, 100));
    assert_eq!(rate.tick(1, 5, now + 2 * SEC), target(2000, 30, 100));
}

#[test]
fn rtt_doubling_halves_bitrate() {
    let (mut rate, now) = controller();
    rate.tick(0, 20, now + SEC);

    assert_eq!(rate.tick(0, 40, now + 2 * SEC).bitrate_kbps, 2000);
}

#[test]
fn lan_jitter_is_no_congestion() {
    let (mut rate, now) = controller();
    rate.tick(0, 1, now + SEC);

    assert_eq!(rate.tick(0, 4, now + 2 * SEC).bitrate_kbps, 4000);
}

#[test]
fn floor_500_kbps() {
    let (mut rate, now) = controller();
    let mut last = START;
    for s in 1..=10 {
        last = rate.tick(2, 5, now + s * SEC);
    }

    assert_eq!(last.bitrate_kbps, 500);
}

#[test]
fn clear_5s_adds_10_percent() {
    let (mut rate, now) = controller();
    for s in 1..5 {
        assert_eq!(rate.tick(0, 5, now + s * SEC).bitrate_kbps, 4000);
    }

    assert_eq!(rate.tick(0, 5, now + 5 * SEC).bitrate_kbps, 4400);
    assert_eq!(rate.tick(0, 5, now + 6 * SEC).bitrate_kbps, 4400);
    assert_eq!(rate.tick(0, 5, now + 10 * SEC).bitrate_kbps, 4840);
}

#[test]
fn bitrate_capped_at_12000() {
    let (mut rate, now) = controller();
    let mut last = START;
    for s in 1..=100 {
        last = rate.tick(0, 5, now + 5 * s * SEC);
    }

    assert_eq!(last.bitrate_kbps, 12_000);
}

#[test]
fn below_1000_scales_then_drops_fps() {
    let (mut rate, now) = controller();
    let steps: Vec<_> = (1..=5).map(|s| rate.tick(2, 5, now + s * SEC)).collect();

    assert_eq!(
        steps,
        [
            target(2000, 30, 100),
            target(1000, 30, 100),
            target(500, 30, 75),
            target(500, 15, 75),
            target(500, 15, 75),
        ]
    );
}

#[test]
fn recovers_in_reverse_order() {
    let (mut rate, now) = controller();
    for s in 1..=4 {
        rate.tick(2, 5, now + s * SEC);
    }
    let mut at = now + 4 * SEC;
    let mut seen = Vec::new();
    for _ in 0..12 {
        at += 5 * SEC;
        let t = rate.tick(0, 5, at);
        if seen.last() != Some(&(t.fps, t.scale_pct)) {
            seen.push((t.fps, t.scale_pct));
        }
    }

    // Frames come back before resolution, once over 1 Mbit/s.
    assert_eq!(seen, [(15, 75), (30, 75), (30, 100)]);
}

#[test]
fn slow_flag_under_start_bitrate() {
    let (mut rate, now) = controller();
    assert!(!rate.slow());

    rate.tick(2, 5, now + SEC);
    assert!(rate.slow());

    rate.tick(0, 5, now + 6 * SEC);
    assert!(rate.slow(), "2200 kbps is still under the start");
}
