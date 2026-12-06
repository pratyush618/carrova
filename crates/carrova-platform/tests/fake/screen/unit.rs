use std::time::Duration;

use super::CaptureEvent;
use crate::fake::FakePlatform;
use crate::{CaptureRequest, CaptureTarget, Codec, Platform, PlatformError, ScreenCapture, Size};

const WAIT: Duration = Duration::from_millis(10);

fn request() -> CaptureRequest {
    CaptureRequest {
        max_size: Size { w: 1280, h: 720 },
        codecs: vec![Codec::Vp8],
        restore_token: None,
        peer: "Laptop".into(),
    }
}

fn counter(capture: &mut dyn ScreenCapture) -> (u64, bool) {
    let frame = capture.next_frame(WAIT).unwrap().unwrap();
    let bytes: [u8; 8] = frame.data.as_slice().try_into().unwrap();
    (u64::from_be_bytes(bytes), frame.key)
}

#[test]
fn fake_capture_yields_counter_frames() {
    let tmp = tempfile::TempDir::new().unwrap();
    let p = FakePlatform::with_home(tmp.path());
    assert!(p.screen_encoders().is_empty());
    p.set_screen_encoders(vec![Codec::Vp8]);
    assert_eq!(p.screen_encoders(), vec![Codec::Vp8]);

    let mut capture = p.start_screen_capture(&request()).unwrap();
    let config = capture.config();
    assert_eq!(config.codec, Codec::Vp8);
    assert_eq!(config.size, Size { w: 1280, h: 720 });

    let frames: Vec<_> = (0..31).map(|_| counter(capture.as_mut())).collect();
    assert_eq!(frames[0], (1, true));
    assert_eq!(frames[1], (2, false));
    assert_eq!(frames[30], (31, true), "every 30th frame is a key");

    capture.keyframe();
    let target = CaptureTarget {
        bitrate_kbps: 2000,
        fps: 15,
        scale_pct: 75,
    };
    capture.set_target(target);
    assert_eq!(counter(capture.as_mut()), (32, true));
    assert_eq!(
        p.capture_events(),
        vec![
            CaptureEvent::Started,
            CaptureEvent::Keyframe,
            CaptureEvent::Target(target)
        ]
    );
    assert_eq!(p.frames_taken(), 32);
}

#[test]
fn fake_next_frame_returns_newest_only() {
    let tmp = tempfile::TempDir::new().unwrap();
    let p = FakePlatform::with_home(tmp.path());
    let mut capture = p.start_screen_capture(&request()).unwrap();
    assert_eq!(counter(capture.as_mut()).0, 1);

    p.capture_frames(5);
    assert_eq!(counter(capture.as_mut()).0, 6, "older frames dropped");
    assert_eq!(counter(capture.as_mut()).0, 7);
    assert_eq!(p.frames_taken(), 3);
}

#[test]
fn fake_resize_changes_config() {
    let tmp = tempfile::TempDir::new().unwrap();
    let p = FakePlatform::with_home(tmp.path());
    let mut capture = p.start_screen_capture(&request()).unwrap();
    counter(capture.as_mut());

    p.resize_capture(Size { w: 800, h: 600 });
    assert_eq!(capture.config().size, Size { w: 800, h: 600 });
    assert!(
        counter(capture.as_mut()).1,
        "first frame after resize is a key"
    );
}

#[test]
fn fake_end_returns_ended() {
    let tmp = tempfile::TempDir::new().unwrap();
    let p = FakePlatform::with_home(tmp.path());
    let mut capture = p.start_screen_capture(&request()).unwrap();
    p.end_capture();
    assert!(matches!(
        capture.next_frame(WAIT),
        Err(PlatformError::Ended)
    ));

    // A new share starts live again.
    let mut capture = p.start_screen_capture(&request()).unwrap();
    assert!(capture.next_frame(WAIT).unwrap().is_some());
}

#[test]
fn fake_user_stop_returns_stopped() {
    let tmp = tempfile::TempDir::new().unwrap();
    let p = FakePlatform::with_home(tmp.path());
    let mut capture = p.start_screen_capture(&request()).unwrap();
    assert_eq!(p.capture_peer().as_deref(), Some("Laptop"));
    p.stop_capture_by_user();
    assert!(matches!(
        capture.next_frame(WAIT),
        Err(PlatformError::Stopped)
    ));

    // A new share starts live again.
    let mut capture = p.start_screen_capture(&request()).unwrap();
    assert!(capture.next_frame(WAIT).unwrap().is_some());
}

#[test]
fn fake_drop_records_dropped() {
    let tmp = tempfile::TempDir::new().unwrap();
    let p = FakePlatform::with_home(tmp.path());
    drop(p.start_screen_capture(&request()).unwrap());
    assert_eq!(
        p.capture_events(),
        vec![CaptureEvent::Started, CaptureEvent::Dropped]
    );
}

#[test]
fn fake_denied_capture() {
    let tmp = tempfile::TempDir::new().unwrap();
    let p = FakePlatform::with_home(tmp.path());
    p.deny_capture(true);
    assert!(matches!(
        p.start_screen_capture(&request()),
        Err(PlatformError::Denied)
    ));
    assert!(p.capture_events().is_empty());
}

#[test]
fn fake_restore_token_echoes_request() {
    let tmp = tempfile::TempDir::new().unwrap();
    let p = FakePlatform::with_home(tmp.path());
    let mut req = request();
    req.restore_token = Some("t1".into());
    let capture = p.start_screen_capture(&req).unwrap();
    assert_eq!(capture.restore_token().as_deref(), Some("t1"));
    drop(capture);
    let capture = p.start_screen_capture(&request()).unwrap();
    assert!(
        capture.restore_token().is_some(),
        "a fresh share issues a token"
    );
}
