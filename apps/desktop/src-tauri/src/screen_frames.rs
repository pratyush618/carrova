//! The frames of the screens shown here: the link supervisor's
//! [`FrameSink`], routing each session's config and frames to the
//! channel its viewer registered (`screen_attach`).
//!
//! Every message is a pinned 18-byte little-endian header, `u8 kind`
//! (0 config, 1 frame), `u8 key`, `u64 seq`, `u64 pts_us`, then the
//! payload: a config's is the UTF-8 JSON of its [`VideoConfig`], a
//! frame's its encoded bytes (`parseMessage` in the UI's decoder).
//!
//! Nothing queues here: a frame goes straight to the channel, or, with
//! none attached, is answered discarded so the sharer's credits return.
//! Never logs frames or session ids.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use carrova_core::ecosystem::{FrameOutcome, FrameSink, ScreenSessionId};
use carrova_platform::VideoConfig;
use tauri::ipc::{Channel, InvokeResponseBody};

use crate::ops::ecosystem::process_link;

const HEADER_LEN: usize = 18;
const CONFIG: u8 = 0;
const FRAME: u8 = 1;

/// One framed message.
fn message(kind: u8, key: bool, seq: u64, pts_us: u64, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(HEADER_LEN + payload.len());
    out.extend_from_slice(&[kind, u8::from(key)]);
    out.extend_from_slice(&seq.to_le_bytes());
    out.extend_from_slice(&pts_us.to_le_bytes());
    out.extend_from_slice(payload);
    out
}

/// Frame `seq` as the UI receives it.
fn frame_message(seq: u64, key: bool, pts_us: u64, data: &[u8]) -> Vec<u8> {
    message(FRAME, key, seq, pts_us, data)
}

/// One viewed session's side of the sink.
#[derive(Default)]
struct Viewer {
    channel: Option<Channel<InvokeResponseBody>>,
    /// The last config, framed, for a channel attached after it came.
    config: Option<Vec<u8>>,
}

type Discard = Box<dyn Fn(ScreenSessionId, u64) + Send + Sync>;

/// Routes each viewed session's config and frames to its viewer's
/// channel.
pub struct ChannelSink {
    // shortcut: a session never attached keeps its framed config (bytes)
    // until the app quits; drop entries on `ScreenEvent::Ended` if it shows.
    viewers: Mutex<HashMap<ScreenSessionId, Viewer>>,
    /// Answers a frame no viewer will see.
    discard: Discard,
}

impl fmt::Debug for ChannelSink {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ChannelSink").finish_non_exhaustive()
    }
}

impl ChannelSink {
    /// A sink answering frames that reach no channel with `discard`.
    pub fn new(discard: impl Fn(ScreenSessionId, u64) + Send + Sync + 'static) -> Self {
        Self {
            viewers: Mutex::default(),
            discard: Box::new(discard),
        }
    }

    /// Send session `id`'s messages to `channel` from now on (replacing an
    /// earlier one), starting with its last config.
    pub fn attach(&self, id: ScreenSessionId, channel: Channel<InvokeResponseBody>) {
        let config = {
            let mut viewers = self.lock();
            let viewer = viewers.entry(id).or_default();
            viewer.channel = Some(channel);
            viewer.config.clone()
        };
        if let Some(config) = config {
            self.send(id, config);
        }
    }

    /// Hand `message` to `id`'s channel; `false` if it has none (a channel
    /// that fails, its window gone, is forgotten).
    fn send(&self, id: ScreenSessionId, message: Vec<u8>) -> bool {
        let Some(channel) = self.lock().get(&id).and_then(|v| v.channel.clone()) else {
            return false;
        };
        if channel.send(InvokeResponseBody::Raw(message)).is_ok() {
            return true;
        }
        if let Some(viewer) = self.lock().get_mut(&id) {
            viewer.channel = None;
        }
        false
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<ScreenSessionId, Viewer>> {
        self.viewers.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl FrameSink for ChannelSink {
    fn config(&self, id: ScreenSessionId, config: &VideoConfig) {
        let Ok(json) = serde_json::to_vec(config) else {
            return;
        };
        let framed = message(CONFIG, false, 0, 0, &json);
        self.lock().entry(id).or_default().config = Some(framed.clone());
        self.send(id, framed);
    }

    fn frame(&self, id: ScreenSessionId, seq: u64, key: bool, pts_us: u64, data: &[u8]) {
        if !self.send(id, frame_message(seq, key, pts_us, data)) {
            (self.discard)(id, seq);
        }
    }
}

/// This process's sink, the one its link supervisor feeds; its unseen
/// frames are answered through [`process_link`].
#[must_use]
pub fn screen_frames() -> Arc<ChannelSink> {
    static FRAMES: LazyLock<Arc<ChannelSink>> = LazyLock::new(|| {
        Arc::new(ChannelSink::new(|id, seq| {
            if let Some(link) = process_link().get() {
                let unseen = FrameOutcome::Discarded {
                    awaiting_key: false,
                };
                // It ended meanwhile: nothing is owed.
                let _ = link.call(|l| l.frame_done(id, seq, unseen));
            }
        }))
    });
    Arc::clone(&FRAMES)
}

#[cfg(test)]
#[path = "../tests/screen_frames/unit.rs"]
mod tests;
