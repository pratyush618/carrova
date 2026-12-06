//! Screen data types: frames never show their bytes, and the config keeps
//! its codec description as a byte string on the CBOR wire.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use carrova_platform::{CaptureRequest, Codec, EncodedFrame, Size, VideoConfig};

#[test]
fn encoded_frame_debug_hides_bytes() {
    let frame = EncodedFrame {
        key: true,
        pts_us: 33_000,
        data: vec![0xAB; 5],
    };
    let shown = format!("{frame:?}");
    assert!(shown.contains("len: 5"), "{shown}");
    assert!(!shown.contains("171"), "{shown}");
    assert!(!shown.to_lowercase().contains("ab,"), "{shown}");
}

#[test]
fn video_config_description_is_a_byte_string() {
    let config = VideoConfig {
        codec: Codec::H264,
        size: Size { w: 1920, h: 1080 },
        description: Some(vec![1, 2, 3]),
    };
    let mut out = Vec::new();
    ciborium::into_writer(&config, &mut out).unwrap();
    // CBOR major type 2 (byte string) of length 3.
    assert!(out.windows(4).any(|w| w == [0x43, 1, 2, 3]));
    let back: VideoConfig = ciborium::from_reader(out.as_slice()).unwrap();
    assert_eq!(back, config);
}

#[test]
fn capture_request_debug_hides_token() {
    let req = CaptureRequest {
        max_size: Size { w: 1920, h: 1080 },
        codecs: vec![Codec::Vp8],
        restore_token: Some("portal-secret".into()),
        peer: String::new(),
    };
    let shown = format!("{req:?}");
    assert!(!shown.contains("portal-secret"), "{shown}");
    assert!(shown.contains("restore_token"), "{shown}");
}
