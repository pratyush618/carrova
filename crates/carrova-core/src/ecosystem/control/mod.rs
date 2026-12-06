//! One link supervisor per user (spec "All go through the one supervisor
//! per user"): the first process takes `<state>/link.lock`, runs the
//! [`Supervisor`] and serves it on `<state>/link.sock`; later processes
//! become clients of it. Either way a front-end holds a
//! [`SupervisorHandle`], which behaves the same.
//!
//! A client sends a [`ControlRequest`] and reads one [`ControlResponse`],
//! as often as it likes on one connection; [`ControlRequest::Subscribe`]
//! turns a connection into a stream of events.

mod client;
mod server;
mod shared;
mod wire;

use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use carrova_crypto::identity::DeviceId;
use carrova_link::{
    ActionResult, AppEntry, CallCommand, CallReply, Feature, FeatureState, NotifyAction,
    ReceivedClip, SmsReply, SmsRequest,
};
use carrova_platform::Codec;
use carrova_platform::phone::Note;

pub use client::ControlClient;
use client::{CONNECT_RETRY, CONNECT_WAIT};
pub use server::ControlServer;
pub use shared::SharedSupervisor;
pub use wire::{ControlError, ControlRequest, ControlResponse, MAX_CONTROL_MESSAGE};

#[cfg(doc)]
use super::Supervisor;
use super::{
    Answer, AskId, ClipSettings, FrameOutcome, FrameSink, HandoffItem, LinkedPeer, NoFrames,
    PeerSource, PhoneSettings, PresenceSource, ScreenSessionId, ScreenSessionView, ScreenSettings,
    SupervisorConfig,
};
use crate::engine::Engine;
use crate::error::Result;
use crate::session::Event;
use crate::store::ensure_dir;

/// Held by the process that runs the user's supervisor.
const LOCK_FILE: &str = "link.lock";
/// Where that process serves it.
const SOCKET_FILE: &str = "link.sock";

/// This process's view of the user's supervisor. Every call behaves the
/// same either way; only a remote refusal arrives as
/// [`ControlError::Failed`] (its message) instead of the typed error.
#[derive(Debug)]
pub enum SupervisorHandle {
    /// It runs here (and is served to other processes).
    Local(ControlServer),
    /// It runs in another process.
    Remote(ControlClient),
}

impl SupervisorHandle {
    fn send(&self, request: ControlRequest) -> Result<ControlResponse> {
        match self {
            Self::Local(server) => server.run(request),
            Self::Remote(client) => client.request(&request),
        }
    }

    fn done(&self, request: ControlRequest) -> Result<()> {
        match self.send(request)? {
            ControlResponse::Done => Ok(()),
            _ => Err(ControlError::Unexpected.into()),
        }
    }

    /// [`Supervisor::status`].
    ///
    /// # Errors
    ///
    /// The control socket failed.
    pub fn status(&self) -> Result<Vec<LinkedPeer>> {
        match self.send(ControlRequest::Status)? {
            ControlResponse::Status(peers) => Ok(peers),
            _ => Err(ControlError::Unexpected.into()),
        }
    }

    /// [`Supervisor::ping`], to the millisecond.
    ///
    /// # Errors
    ///
    /// As [`Supervisor::ping`], or the control socket failed.
    pub fn ping(&self, device: &DeviceId) -> Result<Duration> {
        match self.send(ControlRequest::Ping(*device))? {
            ControlResponse::Pong(ms) => Ok(Duration::from_millis(ms)),
            _ => Err(ControlError::Unexpected.into()),
        }
    }

    /// [`Supervisor::send_clipboard`].
    ///
    /// # Errors
    ///
    /// As [`Supervisor::send_clipboard`], or the control socket failed.
    pub fn send_clipboard(&self, device: &DeviceId) -> Result<()> {
        self.done(ControlRequest::SendClipboard(*device))
    }

    /// [`Supervisor::send_text`].
    ///
    /// # Errors
    ///
    /// As [`Supervisor::send_text`], or the control socket failed.
    pub fn send_text(&self, device: &DeviceId, text: String) -> Result<()> {
        self.done(ControlRequest::SendText(*device, text))
    }

    /// [`Supervisor::send_file`]; `path` must be absolute and name a
    /// regular file.
    ///
    /// # Errors
    ///
    /// [`ControlError::NotAFile`], as [`Supervisor::send_file`], or the
    /// control socket failed.
    pub fn send_file(&self, device: &DeviceId, path: &Path) -> Result<()> {
        self.done(ControlRequest::SendFile(*device, path.to_path_buf()))
    }

    /// [`Supervisor::handoff`]; a file as for [`Self::send_file`].
    ///
    /// # Errors
    ///
    /// As [`Self::send_file`] and [`Supervisor::handoff`].
    pub fn handoff(&self, device: &DeviceId, item: HandoffItem) -> Result<()> {
        self.done(ControlRequest::Handoff(*device, item))
    }

    /// [`Supervisor::retry_file`].
    ///
    /// # Errors
    ///
    /// As [`Supervisor::retry_file`], or the control socket failed.
    pub fn retry_file(&self, id: u64) -> Result<()> {
        self.done(ControlRequest::RetryFile(id))
    }

    /// [`Supervisor::ring`].
    ///
    /// # Errors
    ///
    /// As [`Supervisor::ring`], or the control socket failed.
    pub fn ring(&self, device: &DeviceId) -> Result<()> {
        self.done(ControlRequest::Ring(*device))
    }

    /// [`Supervisor::stop_ring`].
    ///
    /// # Errors
    ///
    /// As [`Supervisor::stop_ring`], or the control socket failed.
    pub fn stop_ring(&self, device: &DeviceId) -> Result<()> {
        self.done(ControlRequest::StopRing(*device))
    }

    /// [`Supervisor::answer`].
    ///
    /// # Errors
    ///
    /// As [`Supervisor::answer`], or the control socket failed.
    pub fn answer(&self, ask: AskId, answer: Answer) -> Result<()> {
        self.done(ControlRequest::Answer(ask, answer))
    }

    /// [`Supervisor::set_feature`].
    ///
    /// # Errors
    ///
    /// As [`Supervisor::set_feature`], or the control socket failed.
    pub fn set_feature(
        &self,
        device: &DeviceId,
        feature: Feature,
        state: FeatureState,
    ) -> Result<()> {
        self.done(ControlRequest::SetFeature(*device, feature, state))
    }

    /// [`Supervisor::clip_history`].
    ///
    /// # Errors
    ///
    /// The control socket failed.
    pub fn clip_history(&self) -> Result<Vec<ReceivedClip>> {
        match self {
            Self::Local(server) => Ok(server.supervisor().clip_history()),
            Self::Remote(client) => client.clip_history(),
        }
    }

    /// [`Supervisor::clear_clip_history`].
    ///
    /// # Errors
    ///
    /// The control socket failed.
    pub fn clear_clip_history(&self) -> Result<()> {
        self.done(ControlRequest::ClearClipHistory)
    }

    /// [`Supervisor::clip_settings`].
    ///
    /// # Errors
    ///
    /// The control socket failed.
    pub fn clip_settings(&self) -> Result<ClipSettings> {
        match self.send(ControlRequest::ClipSettings)? {
            ControlResponse::ClipSettings(settings) => Ok(settings),
            _ => Err(ControlError::Unexpected.into()),
        }
    }

    /// [`Supervisor::set_clip_settings`].
    ///
    /// # Errors
    ///
    /// As [`Supervisor::set_clip_settings`], or the control socket failed.
    pub fn set_clip_settings(&self, settings: ClipSettings) -> Result<()> {
        self.done(ControlRequest::SetClipSettings(settings))
    }

    /// [`Supervisor::notes`].
    ///
    /// # Errors
    ///
    /// As [`Supervisor::notes`], or the control socket failed.
    pub fn notes(&self, device: &DeviceId) -> Result<Vec<Note>> {
        match self.send(ControlRequest::Notes(*device))? {
            ControlResponse::Notes(notes) => Ok(notes),
            _ => Err(ControlError::Unexpected.into()),
        }
    }

    /// [`Supervisor::note_action`].
    ///
    /// # Errors
    ///
    /// As [`Supervisor::note_action`], or the control socket failed.
    pub fn note_action(&self, device: &DeviceId, action: NotifyAction) -> Result<ActionResult> {
        match self.send(ControlRequest::NoteAction(*device, action))? {
            ControlResponse::NoteAction(result) => Ok(result),
            _ => Err(ControlError::Unexpected.into()),
        }
    }

    /// [`Supervisor::sms`].
    ///
    /// # Errors
    ///
    /// As [`Supervisor::sms`], or the control socket failed.
    pub fn sms(&self, device: &DeviceId, request: SmsRequest) -> Result<SmsReply> {
        match self.send(ControlRequest::Sms(*device, request))? {
            ControlResponse::Sms(reply) => Ok(reply),
            _ => Err(ControlError::Unexpected.into()),
        }
    }

    /// [`Supervisor::call`].
    ///
    /// # Errors
    ///
    /// As [`Supervisor::call`], or the control socket failed.
    pub fn call(&self, device: &DeviceId, command: CallCommand) -> Result<CallReply> {
        match self.send(ControlRequest::Call(*device, command))? {
            ControlResponse::Call(reply) => Ok(reply),
            _ => Err(ControlError::Unexpected.into()),
        }
    }

    /// [`Supervisor::phone_settings`].
    ///
    /// # Errors
    ///
    /// The control socket failed.
    pub fn phone_settings(&self) -> Result<PhoneSettings> {
        match self.send(ControlRequest::PhoneSettings)? {
            ControlResponse::PhoneSettings(settings) => Ok(settings),
            _ => Err(ControlError::Unexpected.into()),
        }
    }

    /// [`Supervisor::set_phone_settings`].
    ///
    /// # Errors
    ///
    /// As [`Supervisor::set_phone_settings`], or the control socket failed.
    pub fn set_phone_settings(&self, settings: PhoneSettings) -> Result<()> {
        self.done(ControlRequest::SetPhoneSettings(settings))
    }

    /// [`Supervisor::screen_settings`].
    ///
    /// # Errors
    ///
    /// The control socket failed.
    pub fn screen_settings(&self) -> Result<ScreenSettings> {
        match self.send(ControlRequest::ScreenSettings)? {
            ControlResponse::ScreenSettings(settings) => Ok(settings),
            _ => Err(ControlError::Unexpected.into()),
        }
    }

    /// [`Supervisor::set_screen_settings`].
    ///
    /// # Errors
    ///
    /// As [`Supervisor::set_screen_settings`], or the control socket failed.
    pub fn set_screen_settings(&self, settings: ScreenSettings) -> Result<()> {
        self.done(ControlRequest::SetScreenSettings(settings))
    }

    /// [`Supervisor::phone_apps`].
    ///
    /// # Errors
    ///
    /// As [`Supervisor::phone_apps`], or the control socket failed.
    pub fn phone_apps(&self, device: &DeviceId) -> Result<Vec<AppEntry>> {
        match self.send(ControlRequest::PhoneApps(*device))? {
            ControlResponse::PhoneApps(apps) => Ok(apps),
            _ => Err(ControlError::Unexpected.into()),
        }
    }

    /// [`Supervisor::remind`].
    ///
    /// # Errors
    ///
    /// As [`Supervisor::remind`], or the control socket failed.
    pub fn remind(&self, device: &DeviceId, feature: Feature) -> Result<bool> {
        match self.send(ControlRequest::Remind(*device, feature))? {
            ControlResponse::Reminded(posted) => Ok(posted),
            _ => Err(ControlError::Unexpected.into()),
        }
    }

    /// [`Supervisor::view_screen`]: blocks until the device answers.
    ///
    /// # Errors
    ///
    /// As [`Supervisor::view_screen`], or the control socket failed.
    pub fn view_screen(&self, device: &DeviceId) -> Result<ScreenSessionId> {
        self.session(ControlRequest::ScreenView(*device))
    }

    /// [`Supervisor::share_screen`]: blocks until the device answers.
    ///
    /// # Errors
    ///
    /// As [`Supervisor::share_screen`], or the control socket failed.
    pub fn share_screen(&self, device: &DeviceId) -> Result<ScreenSessionId> {
        self.session(ControlRequest::ScreenShare(*device))
    }

    fn session(&self, request: ControlRequest) -> Result<ScreenSessionId> {
        match self.send(request)? {
            ControlResponse::ScreenSession(id) => Ok(id),
            _ => Err(ControlError::Unexpected.into()),
        }
    }

    /// [`Supervisor::stop_screen`].
    ///
    /// # Errors
    ///
    /// As [`Supervisor::stop_screen`], or the control socket failed.
    pub fn stop_screen(&self, id: ScreenSessionId) -> Result<()> {
        self.done(ControlRequest::ScreenStop(id))
    }

    /// [`Supervisor::stop_all_screens`].
    ///
    /// # Errors
    ///
    /// The control socket failed.
    pub fn stop_all_screens(&self) -> Result<()> {
        self.done(ControlRequest::ScreenStopAll)
    }

    /// [`Supervisor::screen_sessions`].
    ///
    /// # Errors
    ///
    /// The control socket failed.
    pub fn screen_sessions(&self) -> Result<Vec<ScreenSessionView>> {
        match self.send(ControlRequest::ScreenSessions)? {
            ControlResponse::ScreenSessions(sessions) => Ok(sessions),
            _ => Err(ControlError::Unexpected.into()),
        }
    }

    /// [`Supervisor::frame_done`].
    ///
    /// # Errors
    ///
    /// As [`Supervisor::frame_done`], or the control socket failed.
    pub fn frame_done(&self, id: ScreenSessionId, seq: u64, outcome: FrameOutcome) -> Result<()> {
        self.done(ControlRequest::FrameDone(id, seq, outcome))
    }

    /// [`Supervisor::set_decodable_codecs`].
    ///
    /// # Errors
    ///
    /// The control socket failed.
    pub fn set_decodable_codecs(&self, codecs: Vec<Codec>) -> Result<()> {
        self.done(ControlRequest::SetDecodableCodecs(codecs))
    }

    /// The supervisor's events from now on (besides the engine's sink of
    /// the process running it). The receiver ends when it stops, or once
    /// it falls more than 1024 events behind.
    ///
    /// # Errors
    ///
    /// The control socket failed.
    pub fn subscribe(&self) -> Result<Receiver<Event>> {
        match self {
            Self::Local(server) => Ok(server.subscribe()),
            Self::Remote(client) => client.subscribe(),
        }
    }
}

/// [`attach_or_start_with`] watching presence, with the spec's pacing.
///
/// # Errors
///
/// As [`attach_or_start_with`].
pub fn attach_or_start(engine: Engine) -> Result<SupervisorHandle> {
    let source = Arc::new(PresenceSource::new(Arc::clone(engine.platform())));
    attach_or_start_with(
        engine,
        source,
        SupervisorConfig::default(),
        Arc::new(NoFrames),
    )
}

/// Attach to the user's supervisor, or, if no process runs one, start it
/// here with `source`, `config` and `frames` and serve it (where the OS has
/// local sockets). Viewed frames reach `frames` only in the process that
/// hosts the supervisor.
///
/// # Errors
///
/// The state directory is unusable, the supervisor could not start or its
/// socket could not be bound, or a running one could not be reached.
pub fn attach_or_start_with(
    engine: Engine,
    source: Arc<dyn PeerSource>,
    config: SupervisorConfig,
    frames: Arc<dyn FrameSink>,
) -> Result<SupervisorHandle> {
    let platform = Arc::clone(engine.platform());
    let dir = platform.state_dir()?;
    ensure_dir(&*platform, &dir, 0o700)?;
    // Lock first: a client must never start (and on drop clear the port
    // file of) a second supervisor. A host still starting has no socket
    // yet; one exiting has none any more but holds the lock a little
    // longer, so retry both: the lock frees soon and this one takes over.
    let started = Instant::now();
    loop {
        if let Some(lock) = platform.try_lock_exclusive(&dir.join(LOCK_FILE))? {
            return ControlServer::start(engine, source, config, frames, lock)
                .map(SupervisorHandle::Local);
        }
        match ControlClient::connect(&platform) {
            Ok(client) => return Ok(SupervisorHandle::Remote(client)),
            Err(e) if started.elapsed() >= CONNECT_WAIT => return Err(e),
            Err(_) => thread::sleep(CONNECT_RETRY),
        }
    }
}

fn spawn(name: &str, f: impl FnOnce() + Send + 'static) -> Result<JoinHandle<()>> {
    Ok(thread::Builder::new().name(name.to_owned()).spawn(f)?)
}
