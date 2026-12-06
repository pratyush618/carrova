/**
 * The fake's screen sessions: a request is answered yes a few steps later, goes live, then a
 * synthetic source sends a config and one frame per step (the first a key frame) to whoever
 * attached, holding at two frames unanswered like the sharer; `screenStop` ends it. The
 * frames' bytes are not real video: a viewer reports them failed or discarded.
 */
import type { BridgeError } from '../../bindings/BridgeError';
import type { EndedView } from '../../bindings/EndedView';
import type { EndedWhy } from '../../bindings/EndedWhy';
import type { GreyReason } from '../../bindings/GreyReason';
import type { LinkedDeviceView } from '../../bindings/LinkedDeviceView';
import type { ScreenEvent } from '../../bindings/ScreenEvent';
import type { ScreenRole } from '../../bindings/ScreenRole';
import type { ScreenSessionId } from '../../bindings/ScreenSessionId';
import type { ScreenSettings } from '../../bindings/ScreenSettings';
import type { StopReason } from '../../bindings/StopReason';
import type { CarrovaPort } from '../port';
import { bridgeError, raise } from '../reject';
import { CANCELLED, later, type Runtime } from './runtime';

/** The bridge's session for linked-device events (`carrova_view::ipc::LINK_SESSION`). */
const LINK = 'link';

/** Pacing steps the other device's user takes to say yes. */
const ASK_STEPS = 4;

/** The synthetic picture's size. */
const SIZE = { w: 1280, h: 720 } as const;

/** Frames the sharer keeps unanswered before it skips capturing (pinned: 2). */
const MAX_IN_FLIGHT = 2;

/** Header: `u8 kind, u8 key, u64 seq, u64 pts_us`, little-endian. */
const HEADER_LEN = 18;

/** One framed message: `kind` 0 config, 1 frame. */
export function screenMessage(
  kind: 0 | 1,
  key: boolean,
  seq: number,
  payload: Uint8Array,
): ArrayBuffer {
  const buf = new ArrayBuffer(HEADER_LEN + payload.length);
  const view = new DataView(buf);
  view.setUint8(0, kind);
  view.setUint8(1, key ? 1 : 0);
  view.setBigUint64(2, BigInt(seq), true);
  view.setBigUint64(10, BigInt(seq) * 33_333n, true);
  new Uint8Array(buf, HEADER_LEN).set(payload);
  return buf;
}

interface Session {
  readonly device: LinkedDeviceView;
  readonly role: ScreenRole;
  /** When it went live (ms); `null` while asking. */
  since: number | null;
  /** Frames sent and not answered yet. */
  inFlight: number;
}

type ScreenPort = Pick<
  CarrovaPort,
  | 'screenView'
  | 'screenShare'
  | 'screenStop'
  | 'screenSessions'
  | 'screenEnded'
  | 'screenAttach'
  | 'screenFrameDone'
  | 'screenSetDecoders'
  | 'screenSettings'
  | 'setScreenSettings'
>;

/** Why a session ended, as the end note says it (`carrova_view::screen::ended_view`). */
const WHY: Readonly<Record<StopReason, EndedWhy>> = {
  User: 'stopped',
  Quit: 'stopped',
  Policy: 'policy',
  Locked: 'locked',
  OsDenied: 'system',
  OsEnded: 'system',
  Protocol: 'failed',
  Unsupported: 'failed',
  Unknown: 'failed',
};

/** What the engine rejects with when a device's screen can't be asked for. */
const REFUSALS: Readonly<Record<GreyReason, BridgeError>> = {
  never: bridgeError('known_device', 'that device lets nobody see its screen'),
  needs_update: bridgeError('peer_too_old', "the other device's Carrova is too old for this"),
  cant_share: bridgeError('screen_unavailable', 'screen sharing is not available with it'),
};

/** The screen commands of a fake port whose linked devices are `devices()`. */
export function fakeScreen(
  runtime: Runtime,
  devices: () => readonly LinkedDeviceView[],
): ScreenPort {
  const sessions = new Map<ScreenSessionId, Session>();
  let nextId = 1;
  let settings: ScreenSettings = { who_can_ask: 'linked', new_links: 'ask' };
  const event = (screen: ScreenEvent) => {
    runtime.engine(LINK, { event: 'screen_session', ...screen });
  };
  const find = (id: ScreenSessionId) =>
    sessions.get(id) ?? raise(bridgeError('screen_ended', 'that screen session has already ended'));
  const end = (id: ScreenSessionId, session: Session, reason: StopReason) => {
    sessions.delete(id);
    // A request withdrawn before its answer ends with no event (`screenView` rejects).
    if (session.since === null) return;
    const seconds = Math.floor((Date.now() - session.since) / 1000);
    event({ kind: 'ended', id, device: session.device.id, role: session.role, seconds, reason });
  };
  const request = async (deviceId: string, push: boolean): Promise<ScreenSessionId> => {
    const id = await later(() => {
      const device =
        devices().find((d) => d.id === deviceId) ??
        raise(bridgeError('known_device', 'no linked device matches'));
      if (device.screen.kind === 'greyed') raise(REFUSALS[device.screen.reason]);
      const busy = [...sessions.values()].some(
        (s) => s.device.id === deviceId || (push && s.role === 'sharer'),
      );
      if (busy) raise(bridgeError('screen_busy', 'a screen session is already running'));
      const role: ScreenRole = push ? 'sharer' : 'viewer';
      const id = nextId++;
      sessions.set(id, { device, role, since: null, inFlight: 0 });
      event({ kind: 'requested', id, device: deviceId, push });
      return id;
    });
    for (let i = 0; i < ASK_STEPS; i++) await runtime.pause();
    const session = sessions.get(id) ?? raise(CANCELLED);
    session.since = Date.now();
    event({
      kind: 'live',
      id,
      device: deviceId,
      role: session.role,
      codec: 'vp8',
      size: push ? SIZE : null,
    });
    return id;
  };
  /** Send `id`'s config, then a frame per step while it lasts and credits allow. */
  const stream = async (id: ScreenSessionId, send: (message: ArrayBuffer) => void) => {
    const config = { codec: 'vp8', size: SIZE, description: null };
    send(screenMessage(0, false, 0, new TextEncoder().encode(JSON.stringify(config))));
    let seq = 0;
    for (let session = sessions.get(id); session !== undefined; session = sessions.get(id)) {
      if (session.inFlight < MAX_IN_FLIGHT) {
        session.inFlight += 1;
        send(screenMessage(1, seq === 0, seq, new Uint8Array([0x9d, 0x01, 0x2a, seq & 0xff])));
        seq += 1;
      }
      await runtime.pause();
    }
  };
  return {
    screenView: (device) => request(device, false),
    screenShare: (device) => request(device, true),
    screenStop: (id) =>
      later(() => {
        end(id, find(id), 'User');
      }),
    screenSessions: (nowMs) =>
      later(() => {
        const live = [...sessions.entries()].filter(([, s]) => s.since !== null);
        const sharer = live.find(([, s]) => s.role === 'sharer');
        const secs = (since: number) => Math.max(0, Math.floor((nowMs - since) / 1000));
        const clock = (s: number) =>
          `${String(Math.floor(s / 60)).padStart(2, '0')}:${String(s % 60).padStart(2, '0')}`;
        return {
          sharing:
            sharer === undefined
              ? null
              : {
                  id: sharer[0],
                  peer_name: sharer[1].device.name,
                  elapsed: clock(secs(sharer[1].since ?? nowMs)),
                  paused: false,
                  note: 'everything_visible',
                },
          viewing: live
            .filter(([, s]) => s.role === 'viewer')
            .map(([id, s]) => ({ id, peer_name: s.device.name, paused: false })),
        };
      }),
    screenEnded: (device, role, seconds, reason) =>
      later((): EndedView => ({
        peer_name: devices().find((d) => d.id === device)?.name ?? device,
        title_key: role === 'sharer' ? 'stopped_viewing' : 'stopped_showing',
        why_key: WHY[reason],
        minutes: Math.ceil(seconds / 60),
      })),
    screenAttach: (id, onMessage) =>
      later(() => {
        if (find(id).role !== 'viewer') raise(bridgeError('session', 'not a viewer session'));
        void stream(id, onMessage);
      }),
    screenFrameDone: (id) =>
      later(() => {
        const session = sessions.get(id);
        if (session !== undefined) session.inFlight = Math.max(0, session.inFlight - 1);
      }),
    screenSetDecoders: () => later(() => undefined),
    screenSettings: () => later(() => settings),
    setScreenSettings: (next) =>
      later(() => {
        settings = next;
      }),
  };
}
