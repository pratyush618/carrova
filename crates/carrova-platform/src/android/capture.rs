//! Screen capture through `Capture.kt` (MediaProjection into a MediaCodec
//! encoder) and the lock screen through `Screen.kt`.
//!
//! The glue writes encoded output to a pipe whose read end Rust owns, as
//! big-endian records: `u32 len, u8 flags, u64 pts_us, len bytes`. Flag
//! bit 0 marks a keyframe, bit 1 a codec config, whose bytes are
//! `u32 w, u32 h` and then the codec description (H.264: avcC; none for
//! VP8). A config comes first and again after every size change. Bit 2
//! marks the last record when the user pressed Stop in Carrova's
//! notification. The parsing is pure, so it is tested on any host.

use std::io::{self, Read};

use crate::{EncodedFrame, PlatformError, Size};

/// Largest record the glue may write (the `Video` lane's frame cap); a
/// longer one ends the capture.
const MAX_RECORD: u32 = 4 * 1024 * 1024;
/// Flag bit: the frame decodes on its own.
const FLAG_KEY: u8 = 1;
/// Flag bit: the record is a codec config, not a frame.
const FLAG_CONFIG: u8 = 2;
/// Flag bit: the user pressed Stop in Carrova's notification; the glue
/// writes this (empty) record last, then closes the pipe.
const FLAG_STOPPED: u8 = 4;
/// What a failed read of the pipe is reported against.
const PIPE: &str = "screen capture pipe";

/// One record from the pipe.
#[derive(Debug, PartialEq, Eq)]
enum Record {
    /// The frames that follow have this size and codec description.
    Config {
        size: Size,
        description: Option<Vec<u8>>,
    },
    /// An encoded frame.
    Frame(EncodedFrame),
}

/// Read the next record.
///
/// # Errors
///
/// [`PlatformError::Ended`] when the glue closed the pipe (capture
/// stopped); [`PlatformError::Stopped`] for the user's Stop record;
/// [`PlatformError::Io`] for a read failure, a record over
/// [`MAX_RECORD`] or a config without its size.
fn read_record(pipe: &mut impl Read) -> Result<Record, PlatformError> {
    let mut header = [0; 13];
    pipe.read_exact(&mut header).map_err(read_failed)?;
    let [l0, l1, l2, l3, flags, pts @ ..] = header;
    let len = u32::from_be_bytes([l0, l1, l2, l3]);
    if len > MAX_RECORD {
        return Err(invalid("record over 4 MiB"));
    }
    let mut payload = vec![0; len as usize];
    pipe.read_exact(&mut payload).map_err(read_failed)?;
    if flags & FLAG_STOPPED != 0 {
        return Err(PlatformError::Stopped);
    }
    if flags & FLAG_CONFIG == 0 {
        return Ok(Record::Frame(EncodedFrame {
            key: flags & FLAG_KEY != 0,
            pts_us: u64::from_be_bytes(pts),
            data: payload,
        }));
    }
    let Some((w, rest)) = payload.split_first_chunk::<4>() else {
        return Err(invalid("config without a size"));
    };
    let Some((h, description)) = rest.split_first_chunk::<4>() else {
        return Err(invalid("config without a size"));
    };
    Ok(Record::Config {
        size: Size {
            w: u32::from_be_bytes(*w),
            h: u32::from_be_bytes(*h),
        },
        description: (!description.is_empty()).then(|| description.to_vec()),
    })
}

/// A closed pipe (even mid-record: the glue stopped) ends the capture.
fn read_failed(e: io::Error) -> PlatformError {
    if e.kind() == io::ErrorKind::UnexpectedEof {
        PlatformError::Ended
    } else {
        PlatformError::io(PIPE, e)
    }
}

fn invalid(what: &'static str) -> PlatformError {
    PlatformError::io(PIPE, io::Error::new(io::ErrorKind::InvalidData, what))
}

/// The newest frame not yet taken, kept decodable. The device encodes
/// every frame before Rust sees it, so dropping an untaken frame breaks
/// the frames after it: both go, and frames are dropped until the next
/// keyframe (which the reader asks for).
#[derive(Debug)]
struct Newest {
    frame: Option<EncodedFrame>,
    wants_key: bool,
}

impl Default for Newest {
    /// Nothing decodes before the first keyframe.
    fn default() -> Self {
        Self {
            frame: None,
            wants_key: true,
        }
    }
}

impl Newest {
    /// Keep `frame` if it decodes after the last frame taken.
    fn push(&mut self, frame: EncodedFrame) {
        if frame.key {
            self.frame = Some(frame);
            self.wants_key = false;
        } else if !self.wants_key {
            // An untaken frame and this one: neither decodes after a drop.
            if self.frame.take().is_some() {
                self.wants_key = true;
            } else {
                self.frame = Some(frame);
            }
        }
    }

    /// The frame to send, if any.
    fn take(&mut self) -> Option<EncodedFrame> {
        self.frame.take()
    }

    fn is_empty(&self) -> bool {
        self.frame.is_none()
    }

    /// Whether frames are dropped until a keyframe.
    fn wants_key(&self) -> bool {
        self.wants_key
    }

    /// The encoder restarted (new config): its frames start with a key.
    fn restart(&mut self) {
        *self = Self::default();
    }
}

#[cfg(target_os = "android")]
pub(super) use live::{encoders, screen_lock, start};

/// The JNI side: the running capture and its reader thread.
#[cfg(target_os = "android")]
mod live {
    use std::fs::File;
    use std::mem;
    use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
    use std::thread;
    use std::time::{Duration, Instant};

    use ::jni::objects::JString;

    use super::super::{jni, lock_state};
    use super::{Newest, PIPE, Record, read_record};
    use crate::{
        CaptureRequest, CaptureTarget, Codec, EncodedFrame, PlatformError, ScreenCapture,
        ScreenLock, Size, VideoConfig,
    };

    /// Codecs by the names `Capture.kt` uses.
    const NAMES: [(Codec, &str); 2] = [(Codec::H264, "h264"), (Codec::Vp8, "vp8")];
    /// Where rate control starts.
    const START: CaptureTarget = CaptureTarget {
        bitrate_kbps: 4000,
        fps: 30,
        scale_pct: 100,
    };
    /// How long the encoder may take to report its first config.
    const FIRST_CONFIG: Duration = Duration::from_secs(10);
    /// Least time between keyframe requests of the reader.
    const KEY_ASK_GAP: Duration = Duration::from_secs(1);

    /// Whether the keyguard shows; any failure is `Unknown`.
    pub(in crate::android) fn screen_lock() -> ScreenLock {
        lock_state(
            jni::call("Screen.isLocked", |env, context| {
                jni::call_static(
                    env,
                    context,
                    "Screen",
                    "isLocked",
                    "(Landroid/content/Context;)Z",
                    &[context.into()],
                )?
                .z()
            })
            .ok(),
        )
    }

    /// Codecs the device encodes from a surface, most preferred first;
    /// none if it cannot say.
    pub(in crate::android) fn encoders() -> Vec<Codec> {
        let names = jni::call("Capture.encoders", |env, context| {
            let names = jni::call_static(
                env,
                context,
                "Capture",
                "encoders",
                "()Ljava/lang/String;",
                &[],
            )?
            .l()?;
            Ok(String::from(env.get_string(&JString::from(names))?))
        })
        .unwrap_or_default();
        names
            .split(',')
            .filter_map(|name| NAMES.iter().find(|(_, n)| *n == name))
            .map(|&(codec, _)| codec)
            .collect()
    }

    /// Ask the user (Android's consent screen), then capture in the
    /// viewer's most preferred codec the device encodes.
    pub(in crate::android) fn start(
        req: &CaptureRequest,
    ) -> Result<Box<dyn ScreenCapture>, PlatformError> {
        let offered = encoders();
        let &(codec, name) = req
            .codecs
            .iter()
            .filter(|codec| offered.contains(codec))
            .find_map(|codec| NAMES.iter().find(|(c, _)| c == codec))
            .ok_or(PlatformError::Unsupported("start_screen_capture"))?;
        let fd = jni::call("Capture.start", |env, context| {
            let name = env.new_string(name)?;
            let peer = env.new_string(&req.peer)?;
            jni::call_static(
                env,
                context,
                "Capture",
                "start",
                "(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;IIII)I",
                &[
                    context.into(),
                    (&name).into(),
                    (&peer).into(),
                    int(req.max_size.w).into(),
                    int(req.max_size.h).into(),
                    int(START.bitrate_kbps).into(),
                    i32::from(START.fps).into(),
                ],
            )?
            .i()
        })?;
        // The glue answers -1 when the user refused or did not answer.
        if fd < 0 {
            return Err(PlatformError::Denied);
        }
        let pipe = jni::file_from_fd(fd).map_err(|e| PlatformError::io(PIPE, e))?;
        // From here on, dropping `capture` stops the glue.
        let mut capture = AndroidCapture {
            shared: Arc::default(),
            config: VideoConfig {
                codec,
                size: Size { w: 0, h: 0 },
                description: None,
            },
        };
        let shared = Arc::clone(&capture.shared);
        thread::Builder::new()
            .name("carrova-capture".into())
            .spawn(move || read_loop(pipe, codec, &shared))
            .map_err(|e| PlatformError::io(PIPE, e))?;
        capture.config = capture.shared.first_config()?;
        Ok(Box::new(capture))
    }

    /// Read records until the pipe closes, keeping the newest frame.
    fn read_loop(mut pipe: File, codec: Codec, shared: &Shared) {
        let mut asked: Option<Instant> = None;
        loop {
            let record = read_record(&mut pipe);
            let mut state = shared.lock();
            let wants_key = match record {
                Ok(Record::Config { size, description }) => {
                    state.config = Some(VideoConfig {
                        codec,
                        size,
                        description,
                    });
                    state.frames.restart();
                    false
                }
                Ok(Record::Frame(frame)) => {
                    state.frames.push(frame);
                    state.frames.wants_key()
                }
                Err(e) => {
                    state.end = Some(e);
                    drop(state);
                    shared.ready.notify_all();
                    return;
                }
            };
            drop(state);
            shared.ready.notify_all();
            if wants_key && asked.is_none_or(|at| at.elapsed() >= KEY_ASK_GAP) {
                asked = Some(Instant::now());
                keyframe();
            }
        }
    }

    /// What the reader thread hands to the capture.
    #[derive(Default)]
    struct Shared {
        state: Mutex<State>,
        ready: Condvar,
    }

    #[derive(Default)]
    struct State {
        config: Option<VideoConfig>,
        frames: Newest,
        /// Why the pipe closed; [`PlatformError::Ended`] once reported.
        end: Option<PlatformError>,
    }

    impl Shared {
        fn lock(&self) -> MutexGuard<'_, State> {
            self.state.lock().unwrap_or_else(PoisonError::into_inner)
        }

        /// Wait for the encoder's first config.
        fn first_config(&self) -> Result<VideoConfig, PlatformError> {
            let (mut state, _) = self
                .ready
                .wait_timeout_while(self.lock(), FIRST_CONFIG, |s| {
                    s.config.is_none() && s.end.is_none()
                })
                .unwrap_or_else(PoisonError::into_inner);
            if let Some(config) = &state.config {
                return Ok(config.clone());
            }
            Err(state.end.take().unwrap_or(PlatformError::Android {
                call: "Capture.start",
                cause: "no encoder output".into(),
            }))
        }
    }

    /// A running capture; dropping it stops the glue.
    struct AndroidCapture {
        shared: Arc<Shared>,
        /// The config of the frame last returned.
        config: VideoConfig,
    }

    impl ScreenCapture for AndroidCapture {
        fn config(&self) -> VideoConfig {
            self.config.clone()
        }

        fn next_frame(&mut self, wait: Duration) -> Result<Option<EncodedFrame>, PlatformError> {
            let (mut state, _) = self
                .shared
                .ready
                .wait_timeout_while(self.shared.lock(), wait, |s| {
                    s.frames.is_empty() && s.end.is_none()
                })
                .unwrap_or_else(PoisonError::into_inner);
            if let Some(frame) = state.frames.take() {
                if let Some(config) = &state.config {
                    self.config = config.clone();
                }
                return Ok(Some(frame));
            }
            match state.end.as_mut() {
                Some(end) => Err(mem::replace(end, PlatformError::Ended)),
                None => Ok(None),
            }
        }

        fn set_target(&mut self, target: CaptureTarget) {
            // A failed call keeps the old target; the next tick tries again.
            let _ = jni::call("Capture.setTarget", |env, context| {
                jni::call_static(
                    env,
                    context,
                    "Capture",
                    "setTarget",
                    "(III)V",
                    &[
                        int(target.bitrate_kbps).into(),
                        i32::from(target.fps).into(),
                        i32::from(target.scale_pct).into(),
                    ],
                )?
                .v()
            });
        }

        fn keyframe(&mut self) {
            keyframe();
        }

        /// Android asks every time: there is no token.
        fn restore_token(&self) -> Option<String> {
            None
        }
    }

    impl Drop for AndroidCapture {
        fn drop(&mut self) {
            // Closes the projection and the pipe; the reader then ends.
            let _ = jni::call("Capture.stop", |env, context| {
                jni::call_static(env, context, "Capture", "stop", "()V", &[])?.v()
            });
        }
    }

    /// Ask the encoder for a keyframe; a failed call is retried by the
    /// next request.
    fn keyframe() {
        let _ = jni::call("Capture.keyframe", |env, context| {
            jni::call_static(env, context, "Capture", "keyframe", "()V", &[])?.v()
        });
    }

    fn int(value: u32) -> i32 {
        i32::try_from(value).unwrap_or(i32::MAX)
    }
}

#[cfg(test)]
#[path = "../../tests/android/capture/unit.rs"]
mod tests;
