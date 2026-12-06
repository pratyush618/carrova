//! Screen sessions between supervisors over loopback: the request, the
//! ask on the target (only its settings decide), the live session and
//! every way it ends. Some peers are dialled raw (outside any supervisor)
//! to play an older or misbehaving Carrova.

use std::net::{Ipv4Addr, SocketAddrV4};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use carrova_core::ecosystem::{
    Answer, AskId, AskKind, PeerState, Role, ScreenEvent, ScreenSessionId, ScreenSettings,
    SeenPeer, Supervisor, SupervisorConfig, WhoCanAsk,
};
use carrova_core::{CoreError, Event};
use carrova_crypto::identity::DeviceId;
use carrova_crypto::pairing::KnownSecret;
use carrova_link::{
    Feature, FeatureState, LaneGate, LaneKind, LinkError, PolicyDoc, PolicyUpdate, RefuseReason,
    ScreenAnswer, ScreenMsg, SessionId, SessionKind, StopReason, accept_lane, open_lane,
    open_lane_for, recv_screen, send_policy, send_screen,
};
use carrova_platform::fake::CaptureEvent;
use carrova_platform::{Codec, ScreenLock, Size};
use carrova_transport::{Connection, Stream};

use crate::supervisor::device::{Device, T, fast, pair, wait_until};

/// The desktop app's supervisor: it serves screen sessions.
pub(super) fn screens() -> SupervisorConfig {
    SupervisorConfig {
        screen_sessions: true,
        ..fast()
    }
}

/// The phone defaults with `screen` set.
pub(super) fn doc(screen: FeatureState) -> PolicyDoc {
    let mut doc = PolicyDoc::phone_defaults();
    doc.features.insert(Feature::Screen, screen);
    doc
}

/// Make `d` able to share its screen: it encodes VP8 and is unlocked.
pub(super) fn sharer(d: &Device) {
    d.platform.inner.set_screen_encoders(vec![Codec::Vp8]);
    d.platform.inner.set_screen_lock(ScreenLock::Unlocked);
}

/// Wait until `sup` is linked to `peer` and holds its `screen` value.
pub(super) fn wait_heard(sup: &Supervisor, peer: &DeviceId, screen: FeatureState) {
    wait_until("the peer's screen setting", || {
        sup.status().iter().any(|p| {
            p.id == *peer
                && p.state == PeerState::Linked
                && p.remote
                    .as_ref()
                    .is_some_and(|r| r.get(Feature::Screen) == screen)
        })
    });
}

/// Low and high linked, both encoding VP8: low allows high `low_screen`,
/// high allows low `high_screen` and runs with `high_config`.
struct Linked {
    low: Device,
    high: Device,
    sl: Supervisor,
    sh: Supervisor,
}

fn linked(low_screen: FeatureState, high_screen: FeatureState) -> Linked {
    linked_with(low_screen, high_screen, screens())
}

fn linked_with(
    low_screen: FeatureState,
    high_screen: FeatureState,
    high_config: SupervisorConfig,
) -> Linked {
    let (low, high, _) = pair(&doc(low_screen));
    high.set_policy(&low.id, &doc(high_screen));
    for d in [&low, &high] {
        sharer(d);
    }
    let (sl, sh) = (low.start(screens()), high.start(high_config));
    low.sees(&high, &sh);
    high.sees(&low, &sl);
    wait_heard(&sl, &high.id, high_screen);
    wait_heard(&sh, &low.id, low_screen);
    Linked { low, high, sl, sh }
}

/// A third device linked to `high` (both allowing the other `screen`),
/// encoding VP8.
fn third(l: &Linked, screen: FeatureState) -> (Device, Supervisor) {
    let third = Device::new("Third");
    let secret = KnownSecret::from_bytes([9; 32]);
    third.know(&l.high, "High", &secret, &doc(screen));
    l.high.know(&third, "Third", &secret, &doc(screen));
    sharer(&third);
    let st = third.start(screens());
    let at = |sup: &Supervisor| SocketAddrV4::new(Ipv4Addr::LOCALHOST, sup.port());
    third.sees(&l.high, &l.sh);
    l.high.source.set(vec![
        SeenPeer {
            id: l.low.id,
            addr: at(&l.sl),
        },
        SeenPeer {
            id: third.id,
            addr: at(&st),
        },
    ]);
    wait_heard(&st, &l.high.id, screen);
    wait_heard(&l.sh, &third.id, screen);
    (third, st)
}

pub(super) fn screen_events(d: &Device) -> Vec<ScreenEvent> {
    d.events()
        .into_iter()
        .filter_map(|e| match e {
            Event::ScreenSession(s) => Some(s),
            _ => None,
        })
        .collect()
}

pub(super) fn wait_screen(d: &Device, what: &str, f: impl Fn(&ScreenEvent) -> bool) -> ScreenEvent {
    let mut found = None;
    wait_until(what, || {
        found = screen_events(d).into_iter().find(&f);
        found.is_some()
    });
    found.unwrap()
}

pub(super) fn is_live(role: Role) -> impl Fn(&ScreenEvent) -> bool {
    move |e| matches!(e, ScreenEvent::Live { role: r, .. } if *r == role)
}

fn lives(d: &Device, role: Role) -> usize {
    screen_events(d).iter().filter(|e| is_live(role)(e)).count()
}

/// The ended sessions of `d`, with why.
fn ended(d: &Device) -> Vec<(ScreenSessionId, StopReason)> {
    screen_events(d)
        .into_iter()
        .filter_map(|e| match e {
            ScreenEvent::Ended { id, reason, .. } => Some((id, reason)),
            _ => None,
        })
        .collect()
}

/// Wait until `d` ended a session; why.
pub(super) fn wait_ended(d: &Device) -> StopReason {
    let ScreenEvent::Ended { reason, .. } = wait_screen(d, "a session ended", |e| {
        matches!(e, ScreenEvent::Ended { .. })
    }) else {
        unreachable!()
    };
    reason
}

/// The screen asks `d` received: `(ask, push)`.
fn screen_asks(d: &Device) -> Vec<(AskId, bool)> {
    d.events()
        .into_iter()
        .filter_map(|e| match e {
            Event::AskReceived {
                ask,
                kind: AskKind::Screen { session, push },
                ..
            } => {
                assert_eq!(session, SessionKind::View);
                Some((ask, push))
            }
            _ => None,
        })
        .collect()
}

/// Wait for the `n`th screen ask on `d` and answer it.
pub(super) fn answer_ask(d: &Device, sup: &Supervisor, n: usize, answer: Answer) -> bool {
    wait_until("the screen ask", || screen_asks(d).len() >= n);
    let (ask, push) = screen_asks(d)[n - 1];
    sup.answer(ask, answer).unwrap();
    push
}

/// `request` on another thread while the target's user answers the
/// `n`th ask with `answer`.
pub(super) fn asked<R: Send>(
    target: &Device,
    sup: &Supervisor,
    n: usize,
    answer: Answer,
    request: impl FnOnce() -> R + Send,
) -> R {
    thread::scope(|s| {
        let requested = s.spawn(request);
        answer_ask(target, sup, n, answer);
        requested.join().unwrap()
    })
}

/// Low sees high's screen after high's user accepts.
fn view_accepted(l: &Linked) -> ScreenSessionId {
    let id = asked(&l.high, &l.sh, 1, Answer::Accept, || {
        l.sl.view_screen(&l.high.id)
    })
    .unwrap();
    wait_screen(&l.low, "low live", is_live(Role::Viewer));
    wait_screen(&l.high, "high live", is_live(Role::Sharer));
    id
}

#[test]
fn view_asks_then_goes_live() {
    let l = linked(FeatureState::Ask, FeatureState::Ask);

    let id = view_accepted(&l);

    assert!(matches!(
        screen_events(&l.low)[0],
        ScreenEvent::Requested { id: i, push: false, device } if i == id && device == l.high.id
    ));
    let viewer = wait_screen(&l.low, "low live", is_live(Role::Viewer));
    assert!(matches!(
        viewer,
        ScreenEvent::Live { id: i, codec: Codec::Vp8, size: None, .. } if i == id
    ));
    let sharer = wait_screen(&l.high, "high live", is_live(Role::Sharer));
    assert!(matches!(
        sharer,
        ScreenEvent::Live { codec: Codec::Vp8, size: Some(_), device, .. } if device == l.low.id
    ));
    assert_eq!(
        l.high.platform.inner.capture_events(),
        [CaptureEvent::Started]
    );
    let sessions = l.sl.screen_sessions();
    assert_eq!(sessions.len(), 1);
    assert_eq!((sessions[0].id, sessions[0].role), (id, Role::Viewer));
    assert_eq!(l.sh.screen_sessions()[0].role, Role::Sharer);
}

#[test]
fn decline_reaches_viewer() {
    let l = linked(FeatureState::Ask, FeatureState::Ask);

    let viewed = asked(&l.high, &l.sh, 1, Answer::Decline, || {
        l.sl.view_screen(&l.high.id)
    });

    assert!(
        matches!(viewed, Err(CoreError::Link(LinkError::Declined))),
        "{viewed:?}"
    );
    assert_eq!(
        lives(&l.low, Role::Viewer) + lives(&l.high, Role::Sharer),
        0
    );
    assert!(l.high.platform.inner.capture_events().is_empty());
    assert!(l.sl.screen_sessions().is_empty());
}

#[test]
fn ask_expires_after_config_expiry() {
    let quick = SupervisorConfig {
        ask_expiry: Duration::from_millis(300),
        ..screens()
    };
    let l = linked_with(FeatureState::Ask, FeatureState::Ask, quick);

    let viewed = l.sl.view_screen(&l.high.id);

    assert!(
        matches!(viewed, Err(CoreError::Link(LinkError::Expired))),
        "{viewed:?}"
    );
    assert_eq!(screen_asks(&l.high).len(), 1);
    l.high
        .wait("ask expired", |e| matches!(e, Event::AskExpired { .. }));
}

#[test]
fn always_allow_skips_ask_but_emits_live_sharer() {
    let l = linked(FeatureState::Ask, FeatureState::On);

    l.sl.view_screen(&l.high.id).unwrap();

    wait_screen(&l.high, "the indicator", is_live(Role::Sharer));
    assert!(screen_asks(&l.high).is_empty());
}

#[test]
fn push_share_asks_viewer_even_when_on() {
    let l = linked(FeatureState::Ask, FeatureState::On);

    let shared = asked(&l.high, &l.sh, 1, Answer::Accept, || {
        l.sl.share_screen(&l.high.id)
    });

    shared.unwrap();
    assert!(screen_asks(&l.high)[0].1, "asked as a push");
    wait_screen(&l.low, "low shares", is_live(Role::Sharer));
    wait_screen(&l.high, "high views", is_live(Role::Viewer));
    assert_eq!(
        l.low.platform.inner.capture_events(),
        [CaptureEvent::Started]
    );
    assert!(l.high.platform.inner.capture_events().is_empty());
}

#[test]
fn push_refused_when_viewer_screen_off() {
    let l = linked(FeatureState::Ask, FeatureState::Off);

    let shared = l.sl.share_screen(&l.high.id);

    assert!(
        matches!(shared, Err(CoreError::FeatureOff(Feature::Screen))),
        "{shared:?}"
    );
    assert!(screen_asks(&l.high).is_empty());
    assert!(l.low.platform.inner.capture_events().is_empty());
}

#[test]
fn no_one_declines_without_asking() {
    let l = linked(FeatureState::Ask, FeatureState::On);
    let no_one = ScreenSettings {
        who_can_ask: WhoCanAsk::NoOne,
        ..ScreenSettings::default()
    };
    l.sh.set_screen_settings(no_one).unwrap();

    let viewed = l.sl.view_screen(&l.high.id);

    assert!(
        matches!(viewed, Err(CoreError::Link(LinkError::Declined))),
        "{viewed:?}"
    );
    assert!(screen_asks(&l.high).is_empty());
    assert!(l.high.platform.inner.capture_events().is_empty());
}

#[test]
fn no_one_ends_running_views() {
    let l = linked(FeatureState::Ask, FeatureState::On);
    l.sl.view_screen(&l.high.id).unwrap();
    wait_screen(&l.high, "high live", is_live(Role::Sharer));

    let no_one = ScreenSettings {
        who_can_ask: WhoCanAsk::NoOne,
        ..ScreenSettings::default()
    };
    l.sh.set_screen_settings(no_one).unwrap();

    assert_eq!(wait_ended(&l.high), StopReason::Policy);
    assert_eq!(wait_ended(&l.low), StopReason::Policy);
}

#[test]
fn second_view_request_busy() {
    let l = linked(FeatureState::Ask, FeatureState::On);
    let (third, st) = third(&l, FeatureState::On);
    l.sl.view_screen(&l.high.id).unwrap();
    wait_screen(&l.high, "high live", is_live(Role::Sharer));

    let second = st.view_screen(&l.high.id);

    assert!(matches!(second, Err(CoreError::ScreenBusy)), "{second:?}");
    assert!(
        screen_events(&third)
            .iter()
            .all(|e| !is_live(Role::Viewer)(e))
    );
    assert!(
        ended(&l.low).is_empty() && ended(&l.high).is_empty(),
        "live session untouched"
    );
    assert_eq!(l.sh.screen_sessions().len(), 1);
}

#[test]
fn double_request_same_device_busy() {
    let l = linked(FeatureState::Ask, FeatureState::Ask);

    let id = thread::scope(|s| {
        let first = s.spawn(|| l.sl.view_screen(&l.high.id));
        wait_until("the first ask", || screen_asks(&l.high).len() == 1);
        // A double click while the first waits for its answer.
        let second = l.sl.view_screen(&l.high.id);
        assert!(matches!(second, Err(CoreError::ScreenBusy)), "{second:?}");
        answer_ask(&l.high, &l.sh, 1, Answer::Accept);
        first.join().unwrap().unwrap()
    });

    wait_screen(&l.low, "low live", is_live(Role::Viewer));
    let again = l.sl.view_screen(&l.high.id);
    assert!(matches!(again, Err(CoreError::ScreenBusy)), "{again:?}");
    assert_eq!(screen_asks(&l.high).len(), 1, "asked once");
    assert_eq!(l.sl.screen_sessions()[0].id, id);
}

/// High runs the app's supervisor allowing low `screen` (and encoding
/// VP8); low dials it raw.
fn raw_viewer(screen: FeatureState) -> (Device, Device, Supervisor, Connection) {
    let (low, high, secret) = pair(&doc(screen));
    sharer(&high);
    let sh = high.start(screens());
    let conn = low.dial(&high, &sh, &secret);
    high.wait("linked", |e| matches!(e, Event::LinkUp { .. }));
    (low, high, sh, conn)
}

fn request(stream: &mut Stream, kind: SessionKind, push: bool) -> ScreenAnswer {
    request_sized(stream, kind, push, None)
}

fn request_sized(
    stream: &mut Stream,
    kind: SessionKind,
    push: bool,
    max_size: Option<Size>,
) -> ScreenAnswer {
    let codecs = if push { vec![] } else { vec![Codec::Vp8] };
    let request = ScreenMsg::Request {
        kind,
        push,
        codecs,
        max_size,
    };
    send_screen(stream, &request).unwrap();
    loop {
        match recv_screen(stream, T).unwrap() {
            ScreenMsg::Answer(answer) => return answer,
            ScreenMsg::Heartbeat => {}
            other => panic!("unexpected {other:?}"),
        }
    }
}

#[test]
fn control_kind_unsupported_in_3a() {
    let (_low, high, _sh, conn) = raw_viewer(FeatureState::On);
    let mut lane = open_lane(&conn, LaneKind::Screen).unwrap();

    let answer = request(&mut lane, SessionKind::Control, false);

    assert_eq!(answer, ScreenAnswer::Unsupported);
    assert!(screen_asks(&high).is_empty());
    assert!(high.platform.inner.capture_events().is_empty());
}

#[test]
fn no_common_codec_unsupported() {
    let l = linked(FeatureState::Ask, FeatureState::Ask);
    l.high.platform.inner.set_screen_encoders(vec![Codec::H264]);

    let viewed = l.sl.view_screen(&l.high.id);

    assert!(
        matches!(viewed, Err(CoreError::ScreenUnavailable)),
        "{viewed:?}"
    );
    assert!(screen_asks(&l.high).is_empty(), "nothing to ask about");
}

#[test]
fn headless_target_is_unavailable() {
    let l = linked_with(FeatureState::Ask, FeatureState::On, fast());

    let viewed = l.sl.view_screen(&l.high.id);

    assert!(
        matches!(viewed, Err(CoreError::ScreenUnavailable)),
        "{viewed:?}"
    );
    let own = l.sh.view_screen(&l.low.id);
    assert!(matches!(own, Err(CoreError::ScreenUnavailable)), "{own:?}");
}

#[test]
fn os_prompt_denied_stops_os_denied() {
    let l = linked(FeatureState::Ask, FeatureState::On);
    l.high.platform.inner.deny_capture(true);

    let id = l.sl.view_screen(&l.high.id).unwrap();

    assert_eq!(wait_ended(&l.low), StopReason::OsDenied);
    assert_eq!(ended(&l.low)[0].0, id);
    assert_eq!(
        lives(&l.high, Role::Sharer),
        0,
        "no indicator: nothing shared"
    );
    assert!(l.sh.screen_sessions().is_empty());
}

#[test]
fn peer_max_size_capped_at_1920() {
    let (_low, high, _sh, conn) = raw_viewer(FeatureState::On);
    let mut lane = open_lane(&conn, LaneKind::Screen).unwrap();
    let huge = Size { w: 7680, h: 4320 };

    let answer = request_sized(&mut lane, SessionKind::View, false, Some(huge));

    assert!(matches!(answer, ScreenAnswer::Accept { .. }), "{answer:?}");
    let size = high.platform.inner.capture_size();
    assert!(size.w <= 1920 && size.h <= 1920, "{size:?}");
}

#[test]
fn viewer_lane_drop_ends_sharer_session() {
    let (_low, high, sh, conn) = raw_viewer(FeatureState::On);
    let mut lane = open_lane(&conn, LaneKind::Screen).unwrap();
    assert!(matches!(
        request(&mut lane, SessionKind::View, false),
        ScreenAnswer::Accept {
            codec: Some(Codec::Vp8),
            ..
        }
    ));
    wait_screen(&high, "high live", is_live(Role::Sharer));

    let dropped = Instant::now();
    drop(lane);

    assert_eq!(wait_ended(&high), StopReason::Quit);
    assert!(
        dropped.elapsed() < Duration::from_secs(2),
        "{:?}",
        dropped.elapsed()
    );
    assert_eq!(
        high.platform.inner.capture_events().last(),
        Some(&CaptureEvent::Dropped)
    );
    assert!(sh.screen_sessions().is_empty());
}

/// Low asks high (which asks its user) over a raw lane, then withdraws
/// the request with `withdraw` while the ask is up: the ask closes at
/// once, long before it would expire, and cannot be answered any more.
/// `withdraw` returns the lane if it keeps it open.
fn withdrawn_while_asked(withdraw: impl FnOnce(Stream) -> Option<Stream>) {
    let (_low, high, sh, conn) = raw_viewer(FeatureState::Ask);
    let mut lane = open_lane(&conn, LaneKind::Screen).unwrap();
    let request = ScreenMsg::Request {
        kind: SessionKind::View,
        push: false,
        codecs: vec![Codec::Vp8],
        max_size: None,
    };
    send_screen(&mut lane, &request).unwrap();
    wait_until("the screen ask", || !screen_asks(&high).is_empty());
    let (ask, _) = screen_asks(&high)[0];

    let withdrawn = Instant::now();
    let _kept = withdraw(lane);

    high.wait(
        "ask withdrawn",
        |e| matches!(e, Event::AskExpired { ask: a } if *a == ask),
    );
    assert!(
        withdrawn.elapsed() < Duration::from_secs(2),
        "{:?}",
        withdrawn.elapsed()
    );
    assert!(matches!(
        sh.answer(ask, Answer::Accept),
        Err(CoreError::AskGone)
    ));
    assert!(high.platform.inner.capture_events().is_empty());
}

#[test]
fn dropped_request_withdraws_ask() {
    withdrawn_while_asked(|_lane| None);
}

#[test]
fn stopped_request_withdraws_ask() {
    withdrawn_while_asked(|mut lane| {
        let stop = ScreenMsg::Stop {
            reason: StopReason::User,
        };
        send_screen(&mut lane, &stop).unwrap();
        // Kept open: the stop alone withdraws it.
        Some(lane)
    });
}

#[test]
fn capture_dropped_when_session_ends() {
    let l = linked(FeatureState::Ask, FeatureState::On);
    let id = l.sl.view_screen(&l.high.id).unwrap();
    wait_screen(&l.high, "high live", is_live(Role::Sharer));

    l.sl.stop_screen(id).unwrap();

    assert_eq!(wait_ended(&l.high), StopReason::User);
    // Rate control may retarget the capture in between.
    let lifecycle: Vec<_> = (l.high.platform.inner.capture_events().into_iter())
        .filter(|e| matches!(e, CaptureEvent::Started | CaptureEvent::Dropped))
        .collect();
    assert_eq!(lifecycle, [CaptureEvent::Started, CaptureEvent::Dropped]);
    assert_eq!(wait_ended(&l.low), StopReason::User);
    assert!(matches!(l.sl.stop_screen(id), Err(CoreError::ScreenEnded)));
}

/// Low's supervisor quits and starts again: a new link to high.
fn reconnect(l: Linked, screen: FeatureState) -> Linked {
    let Linked { low, high, sl, sh } = l;
    sl.stop();
    assert_eq!(wait_ended(&high), StopReason::Quit);
    let sl = low.start(screens());
    low.sees(&high, &sh);
    high.sees(&low, &sl);
    wait_heard(&sl, &high.id, screen);
    Linked { low, high, sl, sh }
}

#[test]
fn reconnect_needs_new_ask() {
    let l = linked(FeatureState::Ask, FeatureState::Ask);
    view_accepted(&l);

    let l = reconnect(l, FeatureState::Ask);
    let again = asked(&l.high, &l.sh, 2, Answer::Accept, || {
        l.sl.view_screen(&l.high.id)
    });

    again.unwrap();
    assert_eq!(screen_asks(&l.high).len(), 2, "asked again");
    wait_until("live again", || lives(&l.high, Role::Sharer) == 2);
}

#[test]
fn always_allow_restarts_with_indicator() {
    let l = linked(FeatureState::Ask, FeatureState::On);
    l.sl.view_screen(&l.high.id).unwrap();
    wait_screen(&l.high, "high live", is_live(Role::Sharer));

    let l = reconnect(l, FeatureState::On);
    l.sl.view_screen(&l.high.id).unwrap();

    wait_until("the indicator again", || lives(&l.high, Role::Sharer) == 2);
    assert!(screen_asks(&l.high).is_empty());
}

#[test]
fn forget_ends_session() {
    let l = linked(FeatureState::Ask, FeatureState::On);
    l.sl.view_screen(&l.high.id).unwrap();
    wait_screen(&l.high, "high live", is_live(Role::Sharer));

    l.high.forget(&l.low.id);
    let _ = l.sh.status();

    assert_eq!(wait_ended(&l.high), StopReason::Policy);
    wait_ended(&l.low);
    assert_eq!(
        l.high.platform.inner.capture_events().last(),
        Some(&CaptureEvent::Dropped)
    );
}

#[test]
fn policy_off_ends_session() {
    let l = linked(FeatureState::Ask, FeatureState::On);
    l.sl.view_screen(&l.high.id).unwrap();
    wait_screen(&l.high, "high live", is_live(Role::Sharer));

    l.sh.set_feature(&l.low.id, Feature::Screen, FeatureState::Off)
        .unwrap();

    assert_eq!(wait_ended(&l.high), StopReason::Policy);
    assert_eq!(wait_ended(&l.low), StopReason::Policy);
}

#[test]
fn stop_all_ends_every_session() {
    let l = linked(FeatureState::On, FeatureState::On);
    let (third, st) = third(&l, FeatureState::On);
    // High views both: two sessions on one device.
    l.sh.view_screen(&l.low.id).unwrap();
    l.sh.view_screen(&third.id).unwrap();
    wait_until("two live", || lives(&l.high, Role::Viewer) == 2);

    l.sh.stop_all_screens();

    wait_until("both ended", || ended(&l.high).len() == 2);
    assert!(ended(&l.high).iter().all(|(_, r)| *r == StopReason::User));
    assert_eq!(wait_ended(&l.low), StopReason::User);
    assert_eq!(wait_ended(&third), StopReason::User);
    assert!(l.sh.screen_sessions().is_empty());
    drop(st);
}

#[test]
fn exactly_one_ended_event_per_session() {
    let l = linked(FeatureState::Ask, FeatureState::On);
    let id = l.sl.view_screen(&l.high.id).unwrap();
    wait_screen(&l.high, "high live", is_live(Role::Sharer));

    // Both sides stop at once, then both quit.
    thread::scope(|s| {
        s.spawn(|| l.sl.stop_screen(id));
        s.spawn(|| l.sh.stop_all_screens());
    });
    wait_ended(&l.low);
    wait_ended(&l.high);
    let Linked { low, high, sl, sh } = l;
    sl.stop();
    sh.stop();

    assert_eq!(ended(&low).len(), 1);
    assert_eq!(ended(&high).len(), 1);
}

/// An older Carrova: it knows no screen lanes.
struct Old;

impl LaneGate for Old {
    fn admit(&self, kind: LaneKind, _: Option<SessionId>) -> Result<(), RefuseReason> {
        match kind {
            LaneKind::Screen | LaneKind::Video | LaneKind::Input => Err(RefuseReason::Unknown),
            _ => Ok(()),
        }
    }
}

#[test]
fn older_peer_marks_screen_unsupported() {
    let (low, high, secret) = pair(&doc(FeatureState::Ask));
    let sh = high.start(screens());
    let conn = Arc::new(low.dial(&high, &sh, &secret));
    let served = Arc::clone(&conn);
    thread::spawn(
        move || {
            while let Ok(_) | Err(LinkError::Refused(_)) = accept_lane(&served, &Old, T) {}
        },
    );
    let mut lane = open_lane(&conn, LaneKind::Policy).unwrap();
    let update = PolicyUpdate {
        doc: doc(FeatureState::Ask),
        name: None,
    };
    send_policy(&mut lane, &update).unwrap();
    wait_heard(&sh, &low.id, FeatureState::Ask);
    assert_eq!(sh.status()[0].screen_supported, None);

    let viewed = sh.view_screen(&low.id);

    assert!(matches!(viewed, Err(CoreError::PeerTooOld)), "{viewed:?}");
    assert_eq!(sh.status()[0].screen_supported, Some(false));
    assert!(sh.screen_sessions().is_empty());
}

#[test]
fn video_lane_admitted_only_from_the_live_sharer() {
    // Raw low pushes its screen to high, which views.
    let (_low, high, sh, conn) = raw_viewer(FeatureState::Ask);
    let mut push = open_lane(&conn, LaneKind::Screen).unwrap();
    let session = thread::scope(|s| {
        let answered = s.spawn(|| request(&mut push, SessionKind::View, true));
        answer_ask(&high, &sh, 1, Answer::Accept);
        match answered.join().unwrap() {
            ScreenAnswer::Accept {
                session,
                codec: None,
                codecs,
                ..
            } => {
                assert_eq!(codecs, [Codec::Vp8]);
                session
            }
            other => panic!("not accepted: {other:?}"),
        }
    });
    wait_screen(&high, "high views", is_live(Role::Viewer));

    assert!(open_lane_for(&conn, LaneKind::Video, session).is_ok());
    let other = SessionId([0; 16]);
    assert!(matches!(
        open_lane_for(&conn, LaneKind::Video, other),
        Err(LinkError::Refused(RefuseReason::NotAllowed))
    ));
    drop(push);
    wait_ended(&high);
    assert!(matches!(
        open_lane_for(&conn, LaneKind::Video, session),
        Err(LinkError::Refused(RefuseReason::NotAllowed))
    ));
}

#[test]
fn video_lane_refused_from_the_viewer() {
    // Raw low views high's screen: high shares, so low may send no video.
    let (_low, high, _sh, conn) = raw_viewer(FeatureState::On);
    let mut lane = open_lane(&conn, LaneKind::Screen).unwrap();
    let ScreenAnswer::Accept { session, .. } = request(&mut lane, SessionKind::View, false) else {
        panic!("not accepted");
    };
    wait_screen(&high, "high live", is_live(Role::Sharer));

    assert!(matches!(
        open_lane_for(&conn, LaneKind::Video, session),
        Err(LinkError::Refused(RefuseReason::NotAllowed))
    ));
}

#[test]
fn initiator_never_does_not_block_request() {
    let l = linked(FeatureState::Off, FeatureState::Ask);

    let viewed = asked(&l.high, &l.sh, 1, Answer::Accept, || {
        l.sl.view_screen(&l.high.id)
    });

    viewed.unwrap();
    wait_screen(&l.high, "high live", is_live(Role::Sharer));
}

#[test]
fn remote_off_blocks_request() {
    let l = linked(FeatureState::On, FeatureState::Off);

    let viewed = l.sl.view_screen(&l.high.id);

    assert!(
        matches!(viewed, Err(CoreError::FeatureOff(Feature::Screen))),
        "{viewed:?}"
    );
    assert!(screen_asks(&l.high).is_empty());
}
