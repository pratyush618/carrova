# Ecosystem Phase 3 Implementation Plan (3a View in detail)

Six tasks, one per layer: 1 spikes, 2 link and transport, 3 platform, 4 core, 5 front-ends, 6 finish. Each task has numbered parts (2.1, 2.2, …); every part runs its own test cycle and commit, so commits stay focused and one stacked PR per task fits.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A linked device can see another linked device's screen (computer ↔ computer, phone → computer mirror, computer → phone), asked on the device being seen, with an indicator that cannot be turned off, pause on lock and adaptive quality. Sub-phases 3b–3d (control, touchpad, keyboard and mouse) are outlined at the end and get their own detailed plan after 3a's exit check.

**Architecture:** Three new lanes on the existing link connection (`Screen` session control, `Video` frames, `Input` reserved until 3b) in `carrova-link`; `LaneOpen` gains an optional session id so the gate binds `Video`/`Input` lanes to one approved session on one connection. `carrova-core::ecosystem::screen` owns sessions, asks, the directional gate, lock pause, frame credits and rate control, and emits typed events; encoded frames reach the front-end through a separate `FrameSink`, not the event stream. Capture and encode live behind new `Platform` methods (Linux: xdg-desktop-portal ScreenCast + PipeWire, X11 SHM fallback, libvpx VP8; Android: MediaProjection + MediaCodec through Kotlin glue and the existing fd hand-off). The webview decodes with WebCodecs.

**Tech Stack:** Rust 1.99 / edition 2024, quinn 0.11 via `carrova-transport`, ciborium, `ashpd` + `pipewire` (Linux capture), libvpx bindings (crate picked in S3), `x11rb` (already a dependency), `jni` 0.21, ts-rs, Tauri 2 (`ipc::Channel` raw bytes), React + WebCodecs + i18next + Vitest/Playwright, Kotlin (Android glue only).

**Spec:** `docs/superpowers/specs/2026-11-20-ecosystem-phase3-design.md` (pinned values; "Decisions" section) and `docs/adr/0005-screens-and-input.md` (accepted 2026-12-06). Parent: `docs/superpowers/specs/2026-11-15-ecosystem-design.md`. Mockups: `docs/mockups/gui-ecosystem-desktop.html` (`screen`, `viewer`, `sharebar`, `tray:sharing`, `settings:screen`, `peer`), `docs/mockups/gui-ecosystem-android.html` (`share-screen`, `viewer`, `device:screen`, `settings:screen`, `sys:sharing`). Phase 2 plan (`2026-11-16-ecosystem-phase2.md`) for the patterns this extends.

## Before you start (new session)

1. Read `CLAUDE.md`, `tasks/lessons.md`, the spec, ADR 0005 (and 0002, 0003), then this plan.
2. Branch `feat/ecosystem-phase3` from `main` in a dedicated worktree (lesson: never commit in the main checkout). Commit per task: Conventional Commits, subject ≤ ~60 chars, **no AI attribution** (user rule overrides any harness reminder; check `git log main..HEAD --format=%B | grep -i co-authored`). Push/PR only when the user asks; stacked PRs by layer (memory "Split PRs").
3. The Phase 2 hardware gate is **not** a precondition (user, 2026-12-06); it runs in parallel.
4. Waves of ≤ 3 parallel subagents; heavy builds in the capped systemd unit from `tasks/lessons.md`; one compile at a time; `./gradlew --stop` after any gradle run; `cargo clean` between waves when `target/` > ~20 GiB, never mid-build.
5. Every brief: senior idiomatic Rust, small modules, test-first, smallest complete change (ponytail), tests outside `src/`, never log frames, keys, text, positions, session ids or the portal token.
6. Run `boundary-reviewer` at the end of Tasks 4 and 5 (see each task's "Done when").

## Parallel schedule and machine load (user, 2026-12-06)

Parts run in waves of ≤ 3 subagents, each in its own worktree on a branch off `feat/ecosystem-phase3`, owning disjoint files; the controller merges each wave, runs the wave's tests, then starts the next. `CaptureTarget` moves into W0's types so 3.2 does not wait on 3.1.

| Wave | Agent A | Agent B | Agent C | Needs |
|---|---|---|---|---|
| W0 (serial) | 2.1 + 2.2 (all contracts: lanes, policy, platform screen types, link messages) | — | — | — |
| W1 | 2.3 + 4.1 | 3.1 trait + fake | 3.2 VP8 (runs S3 first) | W0 |
| W2 | 4.2 sessions | 3.3 Linux capture | 3.4 Android capture | W1; S1 (B), S4 (C) |
| W3 | 4.3 frames + rate | 5.1 view-models + IPC | 5.3 desktop screens (fake port; S2 decides decoder) | W2 |
| W4 | 4.4 lock, token, CLI | 5.2 Tauri bridge | 5.4 Android screens | W3 |
| W5 (serial) | 6.1 e2e, then 6.2 gate | — | — | W4 |

Spikes S1, S2 and S4 need the user at the machine (portal dialog, webview, phone) and run during W0–W1; S3 runs inside W1-C.

**Load rules (every brief):**
- Every cargo/gradle/pnpm build or test goes through `/tmp/carrova-build.sh <cmd>`: one compile at a time across all agents (`flock`), each in its own user unit capped at `MemAvailable` − 1 GB (4–5 GB), `CPUQuota=600%`, nice 15, 2 jobs (1 job and no swap when swap > 1 GB), no sccache. Agents edit in parallel; only compiles queue.
- Shared `CARGO_TARGET_DIR=<repo>/target/phase3` (inside the ignored `target/`) (safe because runs are serialized); `cargo clean` it between waves if it passes ~20 GiB.
- The controller runs `/tmp/carrova-load-mon.sh` as a Monitor the whole time (memory PSI ≥ 40, swap thrash with IO PSI ≥ 50, `MemAvailable` < 2 GB, load ≥ 14, earlyoom/oomd kills; status every 10 min) and acts on every alert: stop the running build unit first, then the newest agent. Never `just ci` while an agent compiles; the wave-end `just ci` runs alone.
- Briefs with gradlew end with `./gradlew --stop`; the controller checks for leftover Gradle/Kotlin daemons after each such agent.

## Global Constraints

- OS code only in `carrova-platform`; `src-tauri` holds no business logic; dependencies point down (front-ends → core → services → platform); services never depend on core.
- **No `carrova-crypto` change, no handshake change** (`Hello`, intents, close codes, `PROTOCOL_VERSION` unchanged). The only transport change is `Stream::set_priority`. Anything else: stop and ask the user (ADR amendment).
- No new `unsafe`; `android/jni.rs` stays the only allow-listed module. Android video bytes reuse `file_from_fd` (`crates/carrova-platform/src/android/jni.rs:103`).
- Never ship an H.264 encoder (no openh264). VP8 (libvpx) is the computer baseline; H.264 only from an OS/device encoder (Android MediaCodec in 3a). libvpx links **only** in desktop builds via Cargo feature `screen` on `carrova-platform`; Android and the CLI do not link it.
- Libraries: `thiserror`; no `unwrap`/`expect`/`panic!` outside tests. `tracing` fields allowed: codec, size, bitrate, fps, counts, durations, end reason. Never: frames or hashes, typed text, key/HID codes, pointer positions, gesture paths, window titles, session ids, portal restore token.
- Tests in `tests/<module>/` (`main.rs` integration, `unit.rs` via `#[path]`); `just test-layout`. Bug fix → regression test first.
- New IPC types: `#[cfg_attr(feature = "ts", derive(ts_rs::TS))]`, listed in `crates/carrova-view/tests/export_bindings/main.rs`; `just bindings`; `just bindings-check`.
- Pinned values: lanes `Screen`, `Video`, `Input` all `version: 1`; `SessionId` = 16 random bytes from the OS RNG (`getrandom`), drawn by the target on approval; per device at most one shared-screen session (more → `Busy`); `VideoFrame` payload ≤ 4 MiB (control frames keep 1 MiB `MAX_FRAME_LEN`); sharer ≤ 2 unacked frames, skip at capture, never after encode; viewer ≤ 2 frames before decode; `Keyframe` request ≤ 1/s; `Feedback` every 1 s; `Heartbeat` after 500 ms without another message on the `Screen` lane; lock polled every 1 s, `Unknown` = locked; asks 60 s, never remembered; priority `Input` > `Screen` > `Video` > other lanes; bitrate start 4 Mbit/s, range 0.5–12 Mbit/s; long edge ≤ 1920 px; static screen: frames on damage plus 1 fps keep-alive; codecs preference `[h264 (OS encoder only), vp8]`.
- Policy: `screen` ∈ ask/on/off (`Group::View`), `input` ∈ ask/off (`Group::Ask`); new phone link `screen=ask, input=off`; new computer link `screen` = Settings "Newly linked devices" (default ask), `input=off`; existing links unchanged (missing keys read `off`). Directional: only the **target's** value gates and decides ask vs auto; a push is admitted only when the viewer's `screen` ≠ off and always asks the viewer.
- Portal restore token at `<state>/screen/portal-token`, mode `0600`; deleted when no device has `screen` = on.
- Headless `carrova link serve` refuses every screen/input session (`Unsupported`).
- Done per task = its tests green; done for 3a = `just ci` green with output shown, `just e2e --link` and `just e2e --screen` PASS.

## Review Focus

1. **Viewer goes away mid-session** (window closed, app quit, phone app swiped away): the sharer's capture stops and its indicator clears within 2 s; no portal/projection stays open. → 4.2 `viewer_lane_drop_ends_sharer_session`, `capture_dropped_when_session_ends`.
2. **Link drops and comes back during a view:** nothing resumes without a fresh yes, except "Always allow viewing", which restarts with the indicator. → 4.2 `reconnect_needs_new_ask`, `always_allow_restarts_with_indicator`.
3. **Sharer's size changes mid-session** (phone rotates, monitor resolution change): a new `Config` precedes the next frame; the viewer reconfigures without a blank stall. → 4.3 `size_change_sends_new_config`; 5.3 Vitest `reconfigures_on_new_config`.
4. **Viewer stops decoding** (window minimised, tab hidden, decoder hung): the sharer holds at two frames in flight, memory stays bounded, and the viewer acks or discards so credits come back. → 4.3 `stalled_viewer_holds_two_frames`; 5.3 Vitest `hidden_viewer_discards_and_acks`.
5. **Second request while one is live** (another device, or a double click): refused `Busy` with a clear message, the live session untouched. → 4.2 `second_view_request_busy`, `double_request_same_device_busy`.

---

## Task 1: Spikes S1–S4 (throwaway, branch `spike/phase3`, never merged)

Results go into the spec's "Spike results" section with numbers. Each spike has a fallback decided up front.

- [ ] **S1 (Ubuntu 24.04 GNOME Wayland + X11 session):** `ashpd` ScreenCast + `pipewire` stream into Rust. Record frame format (SHM vs DMA-BUF, pixel format), damage metadata, restore token behaviour ("Remember this selection" until logout), GNOME indicator + its Stop (does our stream see the end?), what the stream shows while locked. X11: `x11rb` SHM `GetImage` at 30 fps, CPU per frame at 1080p. Fallback: none needed for X11; if PipeWire DMA-BUF only, record the import path needed.
- [ ] **S2 (webviews):** WebCodecs `VideoDecoder` in WebKitGTK on stock Ubuntu 24.04 (VP8, H.264 with default packages) and Android System WebView; `isConfigSupported` answers; decode → canvas latency at 1080p30; raw bytes over a Tauri `ipc::Channel` at 30 fps × ~200 KB. **Fallback if WebKitGTK lacks WebCodecs:** stop, write a Rust-decode plan change (libvpx decode, RGBA over the channel) and ask the user.
- [ ] **S3 (encoder):** pick the libvpx binding crate (maintained, MIT/Apache/BSD; candidates `vpx-encode`, `env-libvpx-sys`); realtime VP8 at 1080p30 on the reference laptop: ms/frame, cores, text legibility at 4 Mbit/s; BGRx → I420 conversion + downscale cost (pick crate or hand-written loop); builds inside the AppImage and `.deb` jobs. **Fallback:** GStreamer `vp8enc` on Linux (spec approach B), plan change to the user.
- [ ] **S4 (Android 13/14/15, real phone):** MediaProjection consent started while `LinkService` runs; add `mediaProjection` service type at runtime; MediaCodec VP8 and H.264 into a pipe fd read by Rust via `file_from_fd`; Android 14 "share one app"; behaviour on lock; `KeyguardManager.isKeyguardLocked` from the service. **Fallback:** phone → computer mirror moves out of 3a (spec + gate line struck), user told.
- [ ] **Step 5:** Commit results on `main`'s docs: `docs(spec): record phase 3 spike results`.

---

## Task 2: Link and transport

Done when 2.1–2.3 are green: `cargo test -p carrova-link -p carrova-transport -p carrova-core`.

### 2.1 Features, lane kinds, session-bound lane open

**Files:**
- Modify: `crates/carrova-link/src/policy.rs`, `crates/carrova-link/src/lane.rs`, `crates/carrova-core/src/ecosystem/features.rs` (gate signature only; new kinds refused `NotAllowed` until 4.1), `crates/carrova-core/src/ecosystem/peer.rs:203` (feature rows `PHASE2` → `PHASE3`), every `LaneGate` impl in tests
- Test: `crates/carrova-link/tests/policy/main.rs`, `crates/carrova-link/tests/lane/main.rs`

**Interfaces:**
- Produces:
  - `Group::View` (states on/ask/off); `Feature::group`: `Screen → View`, `Input → Ask`; `pub const PHASE3: [Feature; 9]` = `PHASE2` + `Screen`, `Input`; `PHASE2` stays.
  - `PolicyDoc::phone_defaults()` adds `screen: ask, input: off`; `computer_defaults()` unchanged (existing links); `pub fn new_computer_defaults(screen: FeatureState) -> PolicyDoc` (= computer defaults + `screen`, `input: off`).
  - `pub fn effective(local: &PolicyDoc, remote: &PolicyDoc, f: Feature) -> FeatureState`: `remote.get(f)` for `Screen`/`Input` (directional, the remote is the target), else `allowed(local, remote, f)`.
  - `LaneKind::{Screen, Video, Input}`; `#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Hash)] pub struct SessionId(pub [u8; 16])` with a `Debug` that prints `SessionId(..)` (never the bytes).
  - `LaneOpen { kind, version, #[serde(default, skip_serializing_if = "Option::is_none")] session: Option<SessionId> }`; `WireOpen` reads `session` leniently (malformed → refused `Unknown`).
  - `pub fn open_lane_for(conn: &Connection, kind: LaneKind, session: SessionId) -> Result<Stream, LinkError>`; `open_lane` unchanged (sends `None`).
  - `LaneGate::admit(&self, kind: LaneKind, session: Option<SessionId>) -> Result<(), RefuseReason>`; `accept_lane` returns `(LaneKind, Option<SessionId>, Stream)`.
- [ ] **Step 1: Failing tests:** `screen_is_view_group_input_is_ask`, `view_group_accepts_on_ask_off` (`validated()`), `phone_defaults_match_spec` (JSON `{"version":1,"features":{"clipboard":"on","files":"ask","handoff":"ask","ring":"on","notifications":"on","messages":"off","calls":"off","screen":"ask","input":"off"}}`), `new_computer_defaults_take_screen_setting`, `existing_doc_without_screen_reads_off`, `effective_screen_is_targets_value` (local off, remote ask → ask; local on, remote off → off), `effective_other_features_two_sided`; lane: `session_roundtrips_to_gate`, `open_without_session_reads_none`, `older_open_without_field_accepted` (CBOR of the Phase 2 `LaneOpen`), `malformed_session_refused_unknown`, `session_id_debug_hides_bytes`.
- [ ] **Step 2–4:** FAIL → implement → PASS (`cargo test -p carrova-link -p carrova-core`).
- [ ] **Step 5: Commit** `feat(link): add screen features and session-bound lanes`.

### 2.2 Screen and Video lane protocols

**Files:**
- Create: `crates/carrova-platform/src/screen.rs` (OS-neutral data types only, re-exported from `lib.rs`), `crates/carrova-link/src/screen.rs`, `crates/carrova-link/src/video.rs`
- Test: `crates/carrova-platform/tests/screen/main.rs`, `crates/carrova-link/tests/screen/main.rs`, `crates/carrova-link/tests/video/main.rs`

**Interfaces:**
- Produces (platform types, `Serialize + Deserialize + Clone + Debug + PartialEq`, `ts` derive): `pub enum Codec { H264, Vp8 }`; `pub struct Size { pub w: u32, pub h: u32 }`; `pub struct VideoConfig { pub codec: Codec, pub size: Size, pub description: Option<Vec<u8>> }` (H.264 avcC; `serde_bytes`); `pub struct EncodedFrame { pub key: bool, pub pts_us: u64, pub data: Vec<u8> }` (Debug prints length only). `pub struct CaptureTarget { pub bitrate_kbps: u32, pub fps: u8, pub scale_pct: u8 }` (here, not in 3.1, so 3.2 can start in W1).
- Produces (`carrova-link::screen`): `pub enum SessionKind { View, Control, Kvm, Touchpad }`; `pub enum ScreenMsg { Request { kind: SessionKind, push: bool, codecs: Vec<Codec>, max_size: Option<Size> }, Answer(ScreenAnswer), Paused { reason: PauseReason }, Resumed, ControlAsk, ControlGranted, ControlTaken, Stop { reason: StopReason }, Keyframe { failed: Option<u64> }, Ack { seq: u64 }, Feedback { rtt_ms: u32, decode_ms: u32, dropped: u32 }, Leave { pos: (u16, u16) }, Heartbeat }` (unknown variants from newer peers decode to an ignorable `Other` and are skipped); `pub enum ScreenAnswer { Accept { session: SessionId, codec: Option<Codec>, codecs: Vec<Codec>, max_size: Option<Size> }, Decline, Expired, Busy, Unsupported, NeedsSetup }`; `pub enum PauseReason { Locked, Protected }`; `pub enum StopReason { User, Policy, Locked, Protocol, Unsupported, OsDenied, OsEnded, Quit }`; `send_screen(&mut Stream, &ScreenMsg)`, `recv_screen(&mut Stream, Duration) -> Result<ScreenMsg, LinkError>`; `pub fn pick_codec(encodable: &[Codec], decodable: &[Codec]) -> Option<Codec>` (first of `[H264, Vp8]` in both).
- Produces (`carrova-link::video`): `pub const MAX_VIDEO_FRAME: u32 = 4 * 1024 * 1024`; `pub struct FrameHeader { pub seq: u64, pub pts_us: u64, pub key: bool, pub len: u32 }`; `enum VideoMsg { Config(VideoConfig), Frame(FrameHeader) }` (frame bytes raw after the header, like `file.rs`); `send_config`, `send_frame(&mut Stream, seq: u64, &EncodedFrame)`; `pub enum VideoItem { Config(VideoConfig), Frame(FrameHeader, Vec<u8>) }`, `recv_video(&mut Stream, Duration) -> Result<VideoItem, LinkError>` (len > max → `LinkError::TooBig`, before reading bytes); `pub struct Credits` with `new(max: usize)`, `try_take(&mut self, seq: u64) -> bool`, `answer(&mut self, seq: u64) -> bool` (false for an unknown/duplicate seq), `in_flight(&self) -> usize`.
- [ ] **Step 1: Failing tests:** `every_screen_msg_roundtrips`, `unknown_screen_msg_skipped`, `pick_prefers_h264_when_both_have_it`, `pick_none_without_common_codec`, `config_then_frames_roundtrip` (bytes intact), `frame_over_4mib_refused_before_body`, `credits_cap_two_in_flight`, `credit_released_by_ack_or_keyframe_failure`, `duplicate_answer_ignored`, `encoded_frame_debug_hides_bytes`.
- [ ] **Step 2–5:** FAIL → implement → PASS → commit `feat(link): add screen and video lanes`.

### 2.3 Stream priority

**Files:** Modify `crates/carrova-transport/src/stream.rs`; Test `crates/carrova-transport/tests/stream/main.rs`

**Interfaces:**
- Produces: `Stream::set_priority(&mut self, priority: i32) -> Result<()>` (wraps `SendStream::set_priority`); `carrova-link` consts `PRIORITY_INPUT = 3`, `PRIORITY_SCREEN = 2`, `PRIORITY_VIDEO = 1` (others stay 0) in `lane.rs`, applied by the opener and the acceptor of those kinds.
- [ ] **Step 1: Failing test:** `priority_set_on_open_lane` (loopback pair; call succeeds on both ends), `high_priority_frame_overtakes_bulk` (loopback: queue 8 MiB on a priority-0 lane, then one frame on a priority-2 lane; the frame arrives before the bulk finishes).
- [ ] **Step 2–5:** FAIL → implement → PASS → commit `feat(transport): add per-lane send priority`.

---

## Task 3: Platform

Done when 3.1–3.4 are green: `cargo test -p carrova-platform --features fake,screen`, `just android-check`, debug APK builds.

### 3.1 Capture trait, settings store hooks, fake

**Files:**
- Modify: `crates/carrova-platform/src/platform.rs`, `src/screen.rs` (2.2), `src/fake/{mod,platform,hooks}.rs`, add `src/fake/screen.rs`
- Test: `crates/carrova-platform/tests/fake/screen.rs` (+ `main.rs` mod line)

**Interfaces:**
- Produces:
  - `pub struct CaptureRequest { pub max_size: Size, pub codecs: Vec<Codec>, pub restore_token: Option<String> }` (Debug hides the token).
  - `pub trait ScreenCapture: Send { fn config(&self) -> VideoConfig; fn next_frame(&mut self, wait: Duration) -> Result<Option<EncodedFrame>, PlatformError>; fn set_target(&mut self, t: CaptureTarget); fn keyframe(&mut self); fn restore_token(&self) -> Option<String>; }` — `next_frame` returns the newest frame captured since the last call (older ones are dropped before encoding), `Ok(None)` on timeout, `Err(PlatformError::Ended)` when the OS ended the share (portal Stop, MediaProjection stopped), and the config may change between calls (caller compares `config()`). Dropping it stops capture and closes the portal/projection.
  - `Platform::screen_encoders(&self) -> Vec<Codec>` (default empty) and `Platform::start_screen_capture(&self, req: &CaptureRequest) -> Result<Box<dyn ScreenCapture>, PlatformError>` (default `Unsupported`); `PlatformError::{Ended, Denied}` added if missing (`Denied` = the user refused the OS prompt).
  - Fake: `FakePlatform::set_screen_encoders(Vec<Codec>)`, `deny_capture(bool)`, `capture_events() -> Vec<CaptureEvent>` (`Started`, `Target(CaptureTarget)`, `Keyframe`, `Dropped`), `resize_capture(Size)`, `end_capture()`; frames are a counter pattern with codec `Vp8` passthrough (`data` = 8-byte big-endian counter), key every 30th or on request.
- [ ] **Step 1: Failing tests:** `default_platform_cannot_capture` (`Unsupported`), `fake_capture_yields_counter_frames`, `fake_next_frame_returns_newest_only`, `fake_resize_changes_config`, `fake_end_returns_ended`, `fake_drop_records_dropped`, `capture_request_debug_hides_token`.
- [ ] **Step 2–5:** FAIL → implement → PASS → commit `feat(platform): add screen capture trait and fake`.

### 3.2 VP8 encoder and frame conversion

**Files:**
- Create: `crates/carrova-platform/src/media/{mod,vp8,convert}.rs` behind feature `screen` (`[features] screen = ["dep:<libvpx crate from S3>"]`); `apps/desktop/src-tauri/Cargo.toml` enables it; CLI does not
- Test: `crates/carrova-platform/tests/media/main.rs` (`#![cfg(feature = "screen")]`), `just` recipes run `cargo test -p carrova-platform --features screen`

**Interfaces:**
- Produces: `pub struct RawFrame<'a> { pub size: Size, pub stride: u32, pub format: PixelFormat, pub data: &'a [u8] }`, `pub enum PixelFormat { Bgrx, Rgbx }`; `pub(crate) fn to_i420(frame: &RawFrame, out: Size, buf: &mut Vec<u8>)` (scale to `out`, long edge ≤ 1920, even dimensions); `pub(crate) struct Vp8Encoder` with `new(size: Size, target: CaptureTarget) -> Result<Self, PlatformError>`, `encode(&mut self, i420: &[u8], pts_us: u64, force_key: bool) -> Result<Option<EncodedFrame>, PlatformError>`, `set_target(&mut self, CaptureTarget)` (realtime deadline, error-resilient, CBR, keyframe on request only plus every 10 s).
- [ ] **Step 1: Failing tests:** `i420_of_solid_colour_matches_bt601` (known Y/U/V for red, white), `scales_3840x2160_to_1920x1080`, `odd_size_rounded_to_even`, `first_frame_is_key`, `forced_keyframe_is_key`, `bitrate_change_lowers_frame_size` (static noise pattern, 4000 → 500 kbps, mean size drops ≥ 50 %), `encode_1080p_under_budget` (`#[ignore]`, run by hand: ≤ 15 ms/frame on the reference laptop; record in spec).
- [ ] **Step 2–5:** FAIL → implement → PASS → commit `feat(platform): add VP8 encoder for screen sharing`.

### 3.3 Linux capture (portal + PipeWire, X11)

**Files:**
- Create: `crates/carrova-platform/src/linux/capture/{mod,portal,x11}.rs`; Modify `src/linux/mod.rs` (trait methods), `Cargo.toml` (`ashpd`, `pipewire` under `cfg(target_os = "linux")` and feature `screen`)
- Test: `crates/carrova-platform/tests/linux/capture/unit.rs` (pure parts), manual check list in the spec

**Interfaces:**
- Consumes: 3.1, 3.2.
- Behaviour: Wayland session (`WAYLAND_DISPLAY` set) → ScreenCast portal (`SourceType::Monitor`, cursor embedded, `PersistMode::ExplicitlyRevoked` when a restore token is passed in, else `Application`), PipeWire stream on a capture thread holding only the newest frame; X11 → `x11rb` SHM `GetImage` at the target fps; damage-free frames skipped except a 1 fps keep-alive (compare a BLAKE3 of the frame, already a dependency, in memory only). Portal refusal → `PlatformError::Denied`; portal session closed / PipeWire stream removed → `Ended`. `screen_encoders()` = `[Vp8]` when built with `screen`, else empty.
- [ ] **Step 1: Failing unit tests:** `pick_backend_wayland_vs_x11` (env table), `unchanged_frame_skipped_until_keepalive` (1 fps), `portal_response_codes_map_to_errors` (cancelled → `Denied`, other → `Io`).
- [ ] **Step 2–4:** FAIL → implement → PASS; manual: capture 10 s on GNOME Wayland and on an X11 session through a `#[ignore]` test `capture_smoke_live` writing frame count and sizes only.
- [ ] **Step 5: Commit** `feat(platform): capture the Linux screen via portal and X11`.

### 3.4 Android lock query and capture glue

**Files:**
- Create: `crates/carrova-platform/src/android/capture.rs`, `apps/desktop/src-tauri/gen/android/app/src/main/java/org/byteveda/carrova/platform/{Capture.kt,CaptureActivity.kt,Screen.kt}`
- Modify: `src/android/platform.rs` (`screen_lock`, `screen_encoders`, `start_screen_capture`), `AndroidManifest.xml` (`FOREGROUND_SERVICE_MEDIA_PROJECTION`, `LinkService` type `connectedDevice|mediaProjection`, `CaptureActivity`), `Service.kt` (add/remove the type for a session's length)
- Test: `crates/carrova-platform/tests/android/unit.rs` (pure parsers), Kotlin unit tests beside existing ones

**Interfaces:**
- Pinned pipe format (Kotlin writes, Rust reads, big-endian): `u32 len, u8 flags (bit0 key, bit1 codec-config), u64 pts_us, len bytes`; codec-config bytes become `VideoConfig.description` (H.264 avcC built by Kotlin from csd-0/csd-1); a size change is a new codec-config record with `u32 w, u32 h` prefix. `len` > 4 MiB → `PlatformError::Io` and capture ends.
- `screen_lock()`: `Screen.isLocked()` static (`KeyguardManager.isKeyguardLocked`): `true` → `Locked`, `false` → `Unlocked`, any JNI error → `Unknown`.
- `screen_encoders()`: MediaCodec list, `[H264?, Vp8]` filtered to hardware-or-default encoders present.
- `start_screen_capture`: starts `CaptureActivity` for consent (blocking wait ≤ 60 s for the answer: refused → `Denied`, timeout → `Denied`), then `Capture.start(fd-pipe, codec, maxW, maxH, bitrate)`; `set_target` → `Capture.setBitrate/setFps`; `keyframe` → `PARAMETER_KEY_REQUEST_SYNC_FRAME`; drop → `Capture.stop()` and removes the service type. MediaProjection `onStop` → reader sees EOF → `Ended`.
- [ ] **Step 1: Failing tests:** `parse_frame_record`, `parse_config_record_with_size`, `oversize_record_ends_capture`, `lock_answer_maps` (true/false/error), Kotlin `avcc_from_csd`.
- [ ] **Step 2–4:** FAIL → implement → PASS; `just android-check` (cross build) and a debug APK build.
- [ ] **Step 5: Commit** `feat(platform): capture the Android screen`.

---

## Task 4: Core

Done when 4.1–4.4 are green: `cargo test -p carrova-core -p carrova-cli -p carrova-report`; then `boundary-reviewer` on Tasks 2–4.

### 4.1 Screen settings, defaults, directional gate, headless flag

**Files:**
- Create: `crates/carrova-core/src/ecosystem/screen/{mod,settings}.rs`
- Modify: `ecosystem/features.rs` (gate rows), `ecosystem/supervisor.rs` (`SupervisorConfig.screen_sessions`, `live()` uses `effective`), `ecosystem/pair.rs:234` (new-computer defaults from settings), `ecosystem/control/wire.rs` + `server.rs`, `apps/desktop/src-tauri/src/state.rs` (or wherever `SharedSupervisor::attach` builds the config) sets `screen_sessions: true`
- Test: `crates/carrova-core/tests/ecosystem/screen/settings.rs`, `tests/ecosystem/features/…` (gate), `tests/ecosystem/pair.rs`

**Interfaces:**
- Produces: `pub struct ScreenSettings { pub who_can_ask: WhoCanAsk, pub new_links: FeatureState }` (`WhoCanAsk { Linked, NoOne }`, defaults `Linked`, `Ask`; 3b adds `allow_control`, 3d `share_kvm`), stored at `<state>/screen/settings.json` mode `0600` `{ "version": 1, "who_can_ask": "linked", "new_links": "ask" }` the way `clip_settings.rs` stores its file; `Supervisor::{screen_settings, set_screen_settings}` + `ControlRequest::{ScreenSettings, SetScreenSettings}`.
- `SupervisorConfig { …, pub screen_sessions: bool }`, **default `false`** (fail closed: `link serve` and tests stay headless unless they opt in).
- Gate: `Screen` admitted iff `screen_sessions` and (local `screen` ≠ off or local `input` ≠ off); `Video` admitted iff a live session with that id exists on this connection and the opener holds the sharer role in it (4.2 table); `Input` → `NotAllowed` until 3b. Requests are checked again after reading (`Request.kind` vs the right feature; `who_can_ask = NoOne` refuses non-push view requests with `Decline` without asking).
- [ ] **Step 1: Failing tests:** `settings_default_and_roundtrip`, `settings_file_is_0600`, `new_computer_link_takes_new_links_setting`, `headless_supervisor_refuses_screen_lane`, `screen_lane_refused_when_screen_and_input_off`, `video_lane_without_session_refused`, `input_lane_refused_in_3a`, `initiator_never_does_not_block_request` (local `screen` off, remote ask → request goes out), `remote_off_blocks_request` (`CoreError::FeatureOff(Screen)`).
- [ ] **Step 2–5:** FAIL → implement → PASS → commit `feat(core): gate screen lanes by the target's policy`.

### 4.2 Sessions: request, ask, accept, end

**Files:**
- Create: `crates/carrova-core/src/ecosystem/screen/{table,request,serve}.rs`
- Modify: `ecosystem/asks.rs` (`AskKind::Screen { kind: SessionKind, push: bool }`), `ecosystem/features.rs` (dispatch `LaneKind::Screen` → `serve`), `ecosystem/peer.rs` (`Link` gains nothing: sessions live in the table keyed by connection), `session/events.rs` (new `Event` variants), `ecosystem/supervisor.rs` (public methods), `ecosystem/control/wire.rs`
- Test: `crates/carrova-core/tests/ecosystem/screen/main.rs` (+ `sessions.rs`), two supervisors over the fake platform

**Interfaces:**
- Consumes: 2.1, 2.2, 3.1, 4.1.
- Produces:
  - `pub struct ScreenSessionId(u64)` (local handle for front-ends; `ts`); `pub enum Role { Sharer, Viewer }`.
  - `Event::ScreenSession(ScreenEvent)`; `pub enum ScreenEvent { Requested { id, device, push }, Live { id, device, role, codec, size: Size }, Paused { id, reason: PauseReason }, Resumed { id }, Quality { id, slow: bool }, Ended { id, device, role, seconds: u32, reason: StopReason } }` — `Live` with `role: Sharer` is the indicator signal; the front-end must render it.
  - `Supervisor::view_screen(&self, device: &DeviceId) -> Result<ScreenSessionId>` (pull), `share_screen(&self, device: &DeviceId) -> Result<ScreenSessionId>` (push), `stop_screen(&self, id: ScreenSessionId) -> Result<()>`, `stop_all_screens(&self)`, `screen_sessions(&self) -> Vec<ScreenSessionView>` (`{ id, device, role, kind, since_ms, paused }`), plus `ControlRequest::{ScreenStop, ScreenStopAll, ScreenSessions}`.
  - `table.rs`: `Sessions` keyed by `(connection generation, SessionId)`; `insert` refuses `Busy` when the device already has a shared-screen session (either role); `Sessions::for_video(gen, SessionId, opener_role) -> Option<…>` used by the gate.
- Behaviour: target side reads `Request`; `kind != View` → `Answer::Unsupported` (3a); target's `screen` = `on` and not push → accept without ask; else `Asks::ask` (60 s): Accept → draw `SessionId` (`getrandom`), `Answer::Accept`; Decline/expiry/link close → `Decline`/`Expired`. Sharer picks the codec (`pick_codec(platform.screen_encoders(), viewer codecs)`; none → `Unsupported`); OS prompt after ours: `Denied` → `Stop { OsDenied }`. A session ends on: `Stop` either side, `Screen` lane finished or dropped, link closed (`closed` cancel), forget, target's `screen` → off, `who_can_ask` → `NoOne`, `stop_all_screens`, supervisor stop (`Quit`), capture `Ended` (`OsEnded`). Every end drops the capture guard and emits exactly one `Ended`. Heartbeat sent after 500 ms idle. An older peer refusing the `Screen` lane `Unknown` → `CoreError::PeerTooOld`, and that link's `LinkedPeer.screen_supported` becomes `Some(false)` (reset per link) so the UI greys the action ("Update Carrova on <device> to share screens").
- [ ] **Step 1: Failing tests:** `view_asks_then_goes_live`, `decline_reaches_viewer`, `ask_expires_after_config_expiry`, `always_allow_skips_ask_but_emits_live_sharer`, `push_share_asks_viewer_even_when_on`, `push_refused_when_viewer_screen_off`, `no_one_declines_without_asking`, `second_view_request_busy`, `double_request_same_device_busy`, `control_kind_unsupported_in_3a`, `no_common_codec_unsupported`, `os_prompt_denied_stops_os_denied`, `viewer_lane_drop_ends_sharer_session`, `capture_dropped_when_session_ends` (fake `Dropped`), `reconnect_needs_new_ask`, `always_allow_restarts_with_indicator` (viewer re-requests after reconnect; no ask, `Live{Sharer}` again), `forget_ends_session`, `policy_off_ends_session`, `stop_all_ends_every_session`, `exactly_one_ended_event_per_session`, `older_peer_marks_screen_unsupported`, `control_wire_roundtrip_screen`.
- [ ] **Step 2–5:** FAIL → implement → PASS → commit `feat(core): run screen sessions with asks on the target`.

### 4.3 Frames, credits and adaptive quality

**Files:**
- Create: `crates/carrova-core/src/ecosystem/screen/{frames,rate}.rs`
- Modify: `screen/serve.rs`, `screen/request.rs`, `ecosystem/supervisor.rs` (`start_with` takes `Arc<dyn FrameSink>`; `start` uses a no-op sink)
- Test: `crates/carrova-core/tests/ecosystem/screen/frames.rs`, `tests/ecosystem/screen/rate/unit.rs`

**Interfaces:**
- Produces:
  - `pub trait FrameSink: Send + Sync { fn config(&self, id: ScreenSessionId, config: &VideoConfig); fn frame(&self, id: ScreenSessionId, seq: u64, key: bool, pts_us: u64, data: &[u8]); }` (viewer side; must not block).
  - `pub enum FrameOutcome { Decoded { decode_ms: u32 }, Failed, Discarded }`; `Supervisor::frame_done(&self, id: ScreenSessionId, seq: u64, outcome: FrameOutcome) -> Result<()>` → `Ack { seq }` for Decoded/Discarded, `Keyframe { failed: Some(seq) }` for Failed (core rate-limits plain keyframe asks to 1/s).
  - `rate.rs`: `pub(crate) struct RateController` with `new(start: CaptureTarget)` (4000 kbps, 30 fps, 100 %), `tick(&mut self, backlog: usize, rtt_ms: u32, now: Instant) -> CaptureTarget` per the spec: backlog > 1 or RTT ≥ 2× its 10 s minimum → bitrate ÷ 2 (floor 500); 5 s clear → +10 % (cap 12000); below 1000 kbps → scale 75 %, then fps 15; recovery reverses in the opposite order; `slow(&self) -> bool` = bitrate < 4000.
- Behaviour: sharer opens `Video` with `open_lane_for(…, session)`, priority 1, sends `Config` first and again whenever `capture.config()` changes; pulls `next_frame` only when `Credits::try_take` succeeds (≤ 2 in flight), so stalls skip at capture; RTT = time from send to `Ack`; `Feedback` from the viewer every 1 s feeds `tick` every 1 s; `Quality { slow }` emitted on change. Viewer reads `Video`, keeps ≤ 2 undecoded frames (third → `Discarded` ack for the oldest), forwards to `FrameSink`, aggregates `Feedback` from `frame_done`.
- [ ] **Step 1: Failing tests:** `frames_reach_sink_in_order`, `config_precedes_first_frame`, `size_change_sends_new_config`, `stalled_viewer_holds_two_frames` (sink never acks → fake capture sees ≤ 2 frames taken after 1 s), `failed_decode_releases_credit_and_forces_keyframe`, `discarded_frames_are_acked`, `keyframe_requests_limited_to_one_per_second`; rate unit: `backlog_halves_bitrate`, `floor_500_kbps`, `clear_5s_adds_10_percent`, `below_1000_scales_then_drops_fps`, `recovers_in_reverse_order`, `slow_flag_under_start_bitrate`.
- [ ] **Step 2–5:** FAIL → implement → PASS → commit `feat(core): stream screen frames with credits and rate control`.

### 4.4 Lock pause, portal token, redaction, CLI

**Files:**
- Create: `crates/carrova-core/src/ecosystem/screen/{lock,token}.rs`, `apps/cli/src/screen.rs`
- Modify: `screen/serve.rs`, `apps/cli/src/{main.rs,link.rs,render/link.rs}` (`link status` lists sessions; `screen stop`), `crates/carrova-report` redaction tests
- Test: `crates/carrova-core/tests/ecosystem/screen/lock.rs`, `tests/ecosystem/screen/token/unit.rs`, `apps/cli/tests/screen/main.rs`, `crates/carrova-report/tests/redact/…`

**Interfaces:**
- Lock: sharer polls `platform.screen_lock()` every 1 s while live; not `Unlocked` → `Paused { Locked }` sent + `ScreenEvent::Paused`, no frames pulled; `Unlocked` again → `Resumed` + keyframe, no ask.
- Token: `pub(crate) fn load(platform) -> Option<String>`, `save(platform, &str)` (`<state>/screen/portal-token`, `0600`, atomic write), `clear(platform)`; saved after a capture starts if `restore_token()` is `Some`; cleared when `set_feature` leaves no device with `screen` = on and on forget of the last such device.
- CLI: `carrova screen stop` → `ScreenStopAll` (prints how many ended); `carrova link status` adds `screen: viewing Desktop PC 4m` lines from `ScreenSessions`; `carrova devices features <device> screen=ask|on|off input=ask|off` accepted (existing parser; `input=on` rejected with the group's error).
- [ ] **Step 1: Failing tests:** `lock_pauses_frames_and_resumes_without_ask`, `unknown_lock_counts_as_locked`, `token_saved_0600_and_reused`, `token_cleared_when_no_device_always_allows`, CLI `screen_stop_ends_sessions`, `link_status_lists_sessions` (golden), `features_rejects_input_on`; report `failed_session_report_has_no_frame_or_token` (format a `CoreError` chain from a failed session with frame bytes and a token in scope; assert neither appears).
- [ ] **Step 2–5:** FAIL → implement → PASS → commit per concern: `feat(core): pause screen sharing while locked`, `feat(core): keep the portal restore token`, `feat(cli): add screen stop and session status`.

---

## Task 5: View-models, bridge and front-ends

Done when 5.1–5.4 are green: `cargo test -p carrova-view`, `just bindings-check`, `just ui-test`, `just e2e-ui`; then `boundary-reviewer`.

### 5.1 View-models and IPC contract

**Files:**
- Create: `crates/carrova-view/src/screen.rs`; Modify `crates/carrova-view/src/ipc/mod.rs` (commands), `src/tray.rs` (live item), `src/ecosystem.rs` (device actions + `screen` row with three states), `tests/export_bindings/main.rs`; `apps/desktop/src/ipc/fake/*` (fake port: scripted session + synthetic frames)
- Test: `crates/carrova-view/tests/screen/main.rs`, `tests/tray/…`

**Interfaces:**
- Produces: `screen_sessions_view(&[ScreenSessionView], now_ms) -> ScreenSessionsView` (`{ sharing: Option<ShareBarView>, viewing: Vec<ViewerView> }`; `ShareBarView { id, peer_name, elapsed: "mm:ss", paused }`); `device_screen_action(remote: FeatureState, peer_supports: bool) -> ScreenAction` (`View | Greyed { reason: Never | NeedsUpdate | CantShare }`); `share_note(os: OsKind) -> ShareNote` (`Protected | EverythingVisible`; Linux → `EverythingVisible`); `ended_view(device, role, seconds, reason) -> EndedView`; tray `TrayView.live: Option<TrayLive { label_key, peer_name }>`.
- IPC commands (thin over 4.2–4.4 methods): `screen_view(device)`, `screen_share(device)`, `screen_stop(id)`, `screen_frame_done(id, seq, outcome)`, `screen_settings()`, `set_screen_settings(s)`.
- [ ] **Step 1: Failing tests:** `share_bar_timer_format`, `greyed_when_target_never`, `greyed_when_peer_too_old`, `linux_note_says_everything_visible`, `tray_shows_live_share`, `ended_summary_text_keys`.
- [ ] **Step 2–4:** FAIL → implement → PASS; `just bindings`; `just bindings-check`.
- [ ] **Step 5: Commit** `feat(view): add screen sharing view-models and IPC`.

### 5.2 Tauri bridge: frame channel, share bar window

**Files:**
- Create: `apps/desktop/src-tauri/src/commands/screen.rs`, `apps/desktop/src-tauri/src/screen_frames.rs`
- Modify: `src-tauri/src/lib.rs` (register), `state.rs` (pass the `FrameSink` and `screen_sessions: true`), `tray.rs` (live item → Stop), `capabilities/*.json` (new windows)
- Test: `apps/desktop/src-tauri/tests/screen_frames/unit.rs`

**Interfaces:**
- `screen_frames.rs`: `struct ChannelSink` implementing `FrameSink`; per session one `tauri::ipc::Channel<InvokeResponseBody>` registered by command `screen_attach(id, channel)`; frames sent as `InvokeResponseBody::Raw` with a pinned 18-byte little-endian header: `u8 kind (0 config, 1 frame), u8 key, u64 seq, u64 pts_us`, then payload (config payload = UTF-8 JSON of `VideoConfig`). Frames for an unattached session → `frame_done(Discarded)` at once (credits never stall).
- Windows: `viewer-<id>` window opened on `Live{Viewer}`; `sharebar` small undecorated always-on-top window opened on `Live{Sharer}`, closed on `Ended`. No decisions in Rust beyond window lifecycle.
- [ ] **Step 1: Failing tests:** `header_layout_pinned` (bytes for a known frame), `unattached_frames_are_discarded`.
- [ ] **Step 2–5:** FAIL → implement → PASS → commit `feat(tauri): forward screen frames and open the share bar`.

### 5.3 Desktop screens

**Files:**
- Create: `apps/desktop/src/screens/screen/{ShareDialog,Viewer,ShareBar,EndedNote,decoder}.tsx|ts`, `apps/desktop/src/i18n/en/screen.ts`
- Modify: `screens/devices/DevicePage.tsx` + `FeatureRow.tsx` (three-state `screen` row "Screen sharing with this device"; View screen / Share screen actions), `screens/settings/…` (Settings › Screen: who can ask, newly linked devices, "Always on" indicator line), `app/nav` (viewer + sharebar routes), `ipc/port.ts`, `ipc/tauri.ts`, `ipc/fake/*`
- Test: `apps/desktop/tests/screens/screen/*.test.tsx`, Playwright `apps/desktop/e2e/screen.e2e.ts`

**Interfaces:**
- `decoder.ts`: `createDecoder(onFrame: (f: VideoFrame) => void, report: (seq, outcome) => void)` over `VideoDecoder`; keeps ≤ 2 pending, discards oldest beyond (reports `discarded`), reports `failed` on decoder error and waits for the next key frame (frames before it reported `discarded`); `document.hidden` → discard and ack every frame.
- Codecs advertised by the viewer = those `VideoDecoder.isConfigSupported` accepts among `avc1.42E01F`, `vp8`.
- Mockup states: desktop `screen` (ask, asking, portal, denied, live, paused, ended), `viewer` (connecting, live, slow, paused, ended, full), `sharebar`, `tray:sharing`, `settings:screen`, `peer` (greyed reasons, "Update Carrova on <device> to share screens").
- [ ] **Step 1: Failing tests:** Vitest `decoder_keeps_two_pending`, `failed_decode_waits_for_key`, `hidden_viewer_discards_and_acks`, `reconfigures_on_new_config`, `share_bar_shows_timer_and_stop`, `screen_row_has_three_states`, `greyed_view_explains_never`; Playwright over the fake port: every mocked state above renders, axe clean.
- [ ] **Step 2–4:** FAIL → implement → PASS (`just ui-test`, `just e2e-ui`).
- [ ] **Step 5: Commit** per surface: `feat(desktop): add screen viewer`, `feat(desktop): add share dialog and share bar`, `feat(desktop): add screen settings`.

### 5.4 Android screens

**Files:**
- Create: `apps/desktop/src/mobile/screen/{ShareScreen,PhoneViewer}.tsx`, i18n keys in `i18n/en/mobile.ts`
- Modify: `mobile/PhonePage.tsx` (device screen row + actions), `mobile/PhoneSettings.tsx` (Screen and input), Kotlin `Service.kt` ongoing notification with Stop while sharing (`sys:sharing`) → `screen_stop`
- Test: `apps/desktop/tests/mobile/screen/*.test.tsx`

**Interfaces:**
- Reuses `decoder.ts` (5.3) and the IPC commands (5.1). Mockup states: `share-screen` (ask, system, cancelled, live, paused, ended), `viewer` (view states), `device:screen`, `settings:screen`, `sys:sharing`.
- [ ] **Step 1: Failing tests:** `phone_viewer_uses_shared_decoder`, `share_screen_shows_system_step`, `stop_from_notification_ends_session` (fake port).
- [ ] **Step 2–4:** FAIL → implement → PASS; debug APK builds; emulator smoke (view the laptop from the AVD with fake capture on the laptop side).
- [ ] **Step 5: Commit** `feat(mobile): add phone screen sharing and viewer`.

---

## Task 6: Finish 3a

### 6.1 `just e2e --screen`

**Files:**
- Create: `tests/e2e/screen.sh`, `xtask/src/screen_probe.rs` (dev tooling only, never shipped)
- Modify: `tests/e2e/run.sh`, `tests/e2e/Dockerfile` (Xvfb), `justfile` comment, `tests/e2e/README.md`

**Interfaces:**
- `cargo xtask screen-probe serve` runs a supervisor with `screen_sessions: true` and auto-answers nothing (target uses `screen=on` set by `carrova devices features`); `cargo xtask screen-probe view <device> --seconds 5` requests a view and writes a JSON summary `{ "codec": "vp8", "width": W, "height": H, "frames": N, "keyframes": K }` from a counting `FrameSink` that acks every frame `Decoded`. *Builder call (main thread), user may revisit:* a probe binary instead of letting `link serve` opt in, so no shipped binary can share headless.
- Two containers on one network, Xvfb `1280x720` on the target, pairing as `link.sh` does. PASS when codec `vp8`, size `1280x720`, frames ≥ 100 in 5 s, keyframes ≥ 1.
- [ ] **Step 1:** Write `screen.sh` + probe; run `just e2e --screen` → PASS, output pasted in the PR.
- [ ] **Step 2: Commit** `test(e2e): add screen sharing container test`.

### 6.2 Docs, checklist, gate

- [ ] **Step 1:** `docs/PLAN.md` Ecosystem table (3a implemented), `CLAUDE.md` Status, spec "Spike results"/budgets measured, `tasks/todo.md` "Ecosystem Phase 3a — exit gate" with the spec's 3a hardware lines (view the second computer 10 min on GNOME Wayland; mirror the phone; view the laptop from the phone; lock each sharer → paused; Stop from the bar and GNOME's indicator; banking app on the phone → black; glass-to-glass p50 and 30-min phone mirroring battery recorded).
- [ ] **Step 1b:** third-party notices: generate a licence list for the desktop build's Rust crates plus libvpx (BSD-3) and ship it with the AppImage/.deb (user accepted MPL-2.0 `env-libvpx-sys`, 2026-12-06). Commit `docs: add third-party notices`.
- [ ] **Step 2:** `boundary-reviewer` on the branch; fix findings (regression test first).
- [ ] **Step 3:** `just ci`, `just e2e --link`, `just e2e --screen`, `just e2e-ui`; paste output. Commit `docs: record ecosystem phase 3a`.

---

## Outline — 3b, 3c, 3d (detailed plan after 3a's hardware check)

**3b Control** (needs 3a, spike S5: RemoteDesktop portal + `ConnectToEIS` with `reis` on GNOME 46, XTest on X11, Android accessibility `dispatchGesture` + `InputMethod` on a sideloaded APK). Tasks: `carrova-link::input` (events, batch ≤ 64 / 4 KiB, `Text` ≤ 256 B, `Gesture` ≤ 64 points, clamp, `InputAck`); `Platform::start_input_injection -> InputSink` (Linux portal/EIS + XTest; Android `ControlService.kt` accessibility service, inert outside sessions, `NeedsSetup` when off); core control ask/grant/take back, rate limit 2000 events/s over 1 s → `Stop { Protocol }`, per-batch lock check, release-all on every exit, 2 s `Screen`-lane silence = peer gone; `ScreenSettings.allow_control`; desktop `viewer:asking|control|revoked`, `screen:control`, tray `controlled`; Android `control`, `viewer:control`, `sys:controlled`; `e2e --screen` gains an injected click on Xvfb. Tests from the spec: `lock_during_input_injects_nothing`, `idle_session_survives_on_heartbeat`, `lost_peer_detected_without_input`, input after Stop dropped, link drop ends control.

**3c Touchpad** (needs 3b): phone UI `touchpad` sending `PointerRel`, two-finger `Scroll`, tap = `Button`, modifier row `Key`, soft keyboard `Text` on a `Touchpad` session (no video); desktop `kvm:touchpad`; "went away" on laptop sleep.

**3d Keyboard and mouse** (needs 3b, spike S6: InputCapture portal on GNOME 46, barriers, release, prompt frequency, GlobalShortcuts availability). Tasks: `<state>/kvm/layout.json` arrangement (`0600`), crossing state machine (barriers, reuse/open `Kvm` session, `Leave { pos }`, pin, secure-input block via AT-SPI best effort, lock blocks, peer gone → pointer home, no stuck keys), hotkeys (Scroll Lock, Shift + Scroll Lock, Ctrl + Alt + F) with tray fallbacks, clipboard toast on crossing, desktop `kvm` states and settings rows. If S6 fails: 3d moves to its own plan and the crossing line leaves the exit gate (spec "Sub-phases").
