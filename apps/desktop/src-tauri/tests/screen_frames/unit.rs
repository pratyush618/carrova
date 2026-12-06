//! The frame channel: pinned message bytes, unattached frames, attach.
//!
//! `CONFIG_HEX` and `KEY_FRAME_HEX` are twinned in
//! `apps/desktop/tests/screens/screen/decoder.bridge.test.ts`, which
//! decodes them with `parseMessage`: change both or neither.

use std::sync::{Arc, Mutex};

use carrova_core::ecosystem::{FrameSink, ScreenSessionId};
use carrova_platform::{Codec, Size, VideoConfig};
use data_encoding::HEXLOWER;
use tauri::ipc::{Channel, InvokeResponseBody};

use super::{ChannelSink, frame_message};

const CONFIG_HEX: &str = "000000000000000000000000000000000000\
    7b22636f646563223a22767038222c2273697a65223a7b2277223a3634302c2268223a\
    3438307d2c226465736372697074696f6e223a6e756c6c7d";
const KEY_FRAME_HEX: &str = "01010700000000000000758f030000000000deadbeef";

fn vp8() -> VideoConfig {
    VideoConfig {
        codec: Codec::Vp8,
        size: Size { w: 640, h: 480 },
        description: None,
    }
}

type Seen<T> = Arc<Mutex<Vec<T>>>;

fn id(n: u64) -> ScreenSessionId {
    serde_json::from_value(serde_json::json!(n)).unwrap()
}

/// A sink whose unseen frames land in the returned list.
fn sink() -> (ChannelSink, Seen<(ScreenSessionId, u64)>) {
    let discarded = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&discarded);
    let sink = ChannelSink::new(move |id, seq| seen.lock().unwrap().push((id, seq)));
    (sink, discarded)
}

/// A channel whose messages land in the returned list.
fn channel() -> (Channel<InvokeResponseBody>, Seen<Vec<u8>>) {
    let got = Arc::new(Mutex::new(Vec::new()));
    let into = Arc::clone(&got);
    let channel = Channel::new(move |body| {
        if let InvokeResponseBody::Raw(bytes) = body {
            into.lock().unwrap().push(bytes);
        }
        Ok(())
    });
    (channel, got)
}

#[test]
fn header_layout_pinned() {
    let frame = frame_message(7, true, 233_333, &[0xde, 0xad, 0xbe, 0xef]);
    assert_eq!(HEXLOWER.encode(&frame), KEY_FRAME_HEX);

    let (sink, _) = sink();
    let (channel, got) = channel();
    sink.attach(id(1), channel);
    sink.config(id(1), &vp8());
    assert_eq!(HEXLOWER.encode(&got.lock().unwrap()[0]), CONFIG_HEX);
}

#[test]
fn unattached_frames_are_discarded() {
    let (sink, discarded) = sink();
    sink.config(id(1), &vp8());
    sink.frame(id(1), 3, true, 0, &[1, 2, 3]);
    assert_eq!(*discarded.lock().unwrap(), vec![(id(1), 3)]);
}

#[test]
fn attach_replays_config_then_forwards_frames() {
    let (sink, discarded) = sink();
    sink.config(id(1), &vp8());
    let (channel, got) = channel();
    sink.attach(id(1), channel);
    sink.frame(id(1), 7, true, 233_333, &[0xde, 0xad, 0xbe, 0xef]);
    sink.frame(id(2), 1, true, 0, &[1]);

    let got = got.lock().unwrap();
    assert_eq!(got.len(), 2);
    assert_eq!(got[0][0], 0, "the config comes first");
    assert_eq!(HEXLOWER.encode(&got[1]), KEY_FRAME_HEX);
    assert_eq!(*discarded.lock().unwrap(), vec![(id(2), 1)]);
}
