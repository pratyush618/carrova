use super::*;

/// One record as `Capture.kt` writes it.
fn record(flags: u8, pts_us: u64, payload: &[u8]) -> Vec<u8> {
    let len = u32::try_from(payload.len()).unwrap_or(u32::MAX);
    let mut out = len.to_be_bytes().to_vec();
    out.push(flags);
    out.extend_from_slice(&pts_us.to_be_bytes());
    out.extend_from_slice(payload);
    out
}

fn frame(key: bool, pts_us: u64) -> EncodedFrame {
    EncodedFrame {
        key,
        pts_us,
        data: pts_us.to_be_bytes().to_vec(),
    }
}

#[test]
fn parse_frame_record() {
    let bytes = [record(1, 42, b"key"), record(0, 43, b"delta")].concat();
    let mut pipe = bytes.as_slice();
    let key = EncodedFrame {
        key: true,
        pts_us: 42,
        data: b"key".to_vec(),
    };
    let delta = EncodedFrame {
        key: false,
        pts_us: 43,
        data: b"delta".to_vec(),
    };
    assert_eq!(read_record(&mut pipe).ok(), Some(Record::Frame(key)));
    assert_eq!(read_record(&mut pipe).ok(), Some(Record::Frame(delta)));
}

#[test]
fn parse_config_record_with_size() {
    let mut payload = 1080u32.to_be_bytes().to_vec();
    payload.extend_from_slice(&1920u32.to_be_bytes());
    payload.extend_from_slice(&[1, 0x64, 0, 0x1f]);
    let bytes = record(2, 0, &payload);
    let config = read_record(&mut bytes.as_slice()).ok();
    assert_eq!(
        config,
        Some(Record::Config {
            size: Size { w: 1080, h: 1920 },
            description: Some(vec![1, 0x64, 0, 0x1f]),
        })
    );
}

#[test]
fn config_record_without_bytes_has_no_description() {
    let payload = [640u32.to_be_bytes(), 360u32.to_be_bytes()].concat();
    let bytes = record(2, 0, &payload);
    let config = read_record(&mut bytes.as_slice()).ok();
    assert_eq!(
        config,
        Some(Record::Config {
            size: Size { w: 640, h: 360 },
            description: None,
        })
    );
}

#[test]
fn config_record_shorter_than_its_size_is_an_error() {
    let bytes = record(2, 0, &[0, 0, 1]);
    assert!(matches!(
        read_record(&mut bytes.as_slice()),
        Err(PlatformError::Io { .. })
    ));
}

#[test]
fn oversize_record_ends_capture() {
    let mut bytes = (MAX_RECORD + 1).to_be_bytes().to_vec();
    bytes.extend_from_slice(&[0; 9]);
    assert!(matches!(
        read_record(&mut bytes.as_slice()),
        Err(PlatformError::Io { .. })
    ));
}

#[test]
fn closed_pipe_is_ended() {
    assert!(matches!(
        read_record(&mut [].as_slice()),
        Err(PlatformError::Ended)
    ));
    let cut = &record(0, 1, b"frame")[..15];
    assert!(matches!(
        read_record(&mut &cut[..]),
        Err(PlatformError::Ended)
    ));
}

#[test]
fn user_stop_record_is_stopped() {
    // `Capture.kt` writes it just before closing, when Stop was pressed in
    // Carrova's notification.
    let bytes = [record(0, 1, b"frame"), record(4, 0, &[])].concat();
    let mut pipe = bytes.as_slice();
    assert!(read_record(&mut pipe).is_ok());
    assert!(matches!(
        read_record(&mut pipe),
        Err(PlatformError::Stopped)
    ));
}

#[test]
fn first_frame_waits_for_a_key() {
    let mut newest = Newest::default();
    newest.push(frame(false, 1));
    assert!(newest.is_empty());
    assert_eq!(newest.take(), None);
    newest.push(frame(true, 2));
    assert_eq!(newest.take(), Some(frame(true, 2)));
    newest.push(frame(false, 3));
    assert_eq!(newest.take(), Some(frame(false, 3)));
    assert!(!newest.wants_key());
}

#[test]
fn untaken_frame_is_dropped_and_a_key_awaited() {
    let mut newest = Newest::default();
    newest.push(frame(true, 1));
    newest.push(frame(false, 2));
    // Delivering 2 without 1 would break decoding: both go, a key is asked.
    assert_eq!(newest.take(), None);
    assert!(newest.wants_key());
    newest.push(frame(false, 3));
    assert_eq!(newest.take(), None);
    newest.push(frame(true, 4));
    assert!(!newest.wants_key());
    assert_eq!(newest.take(), Some(frame(true, 4)));
}

#[test]
fn newer_key_replaces_an_untaken_frame() {
    let mut newest = Newest::default();
    newest.push(frame(true, 1));
    newest.push(frame(true, 2));
    assert_eq!(newest.take(), Some(frame(true, 2)));
    assert!(!newest.wants_key());
}

#[test]
fn new_config_drops_old_frames_until_a_key() {
    let mut newest = Newest::default();
    newest.push(frame(true, 1));
    newest.restart();
    assert_eq!(newest.take(), None);
    newest.push(frame(false, 2));
    assert_eq!(newest.take(), None);
    newest.push(frame(true, 3));
    assert_eq!(newest.take(), Some(frame(true, 3)));
}
