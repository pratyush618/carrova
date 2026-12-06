use carrova_platform::{Codec, Size, VideoConfig};

use super::*;

fn vp8(w: u32, h: u32) -> VideoConfig {
    VideoConfig {
        codec: Codec::Vp8,
        size: Size { w, h },
        description: None,
    }
}

#[test]
fn summary_counts_frames_and_keyframes_after_config() {
    let mut tally = Tally::default();
    tally.config(vp8(1920, 1080));
    for (seq, key) in [(1, true), (2, false), (3, false), (4, true)] {
        tally.frame(seq, key);
    }
    let s = tally.summary();
    assert_eq!(s["codec"], "vp8");
    assert_eq!(
        (s["width"].as_u64(), s["height"].as_u64()),
        (Some(1920), Some(1080))
    );
    assert_eq!(
        (s["frames"].as_u64(), s["keyframes"].as_u64()),
        (Some(4), Some(2))
    );
    assert_eq!(s["out_of_order"], 0);
    assert_eq!(s["before_config"], 0);
}

#[test]
fn summary_flags_frames_out_of_order_or_before_config() {
    let mut tally = Tally::default();
    tally.frame(5, true);
    tally.config(vp8(640, 480));
    tally.frame(5, false);
    tally.frame(4, false);
    tally.frame(6, false);
    let s = tally.summary();
    assert_eq!(s["before_config"], 1);
    assert_eq!(s["out_of_order"], 2);
}
