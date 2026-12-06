import { useCallback, useEffect, useRef, useState } from 'react';
import type { EndedView } from '../../bindings/EndedView';
import type { ScreenEvent } from '../../bindings/ScreenEvent';
import type { ScreenSessionId } from '../../bindings/ScreenSessionId';
import type { ScreenSessionsView } from '../../bindings/ScreenSessionsView';
import { toBridgeError } from '../../engine/errors';
import type { BridgeError, BridgeEvent, CarrovaPort } from '../../engine/types';
import { decodableCodecs } from '../../screens/screen/decoder';

/** A screen session this device asked for, while the other side decides, or once it failed. */
export interface ScreenAsking {
  /** The device asked. */
  readonly device: string;
  /** This screen is to be shown there (else theirs here). */
  readonly push: boolean;
  /** Why it failed (`null` while waiting). */
  readonly error: BridgeError | null;
}

export interface ScreenController {
  /** The share bar and the screens shown here; refreshed on each event and every second while live. */
  readonly sessions: ScreenSessionsView;
  /** Sessions whose picture dropped quality for a slow network. */
  readonly slow: ReadonlySet<ScreenSessionId>;
  readonly asking: ScreenAsking | null;
  /** The last session's end note, until dismissed. */
  readonly ended: EndedView | null;
  /** Ask to see `device`'s screen here. */
  readonly view: (device: string) => void;
  /** Ask to show this screen on `device`. */
  readonly share: (device: string) => void;
  /** End session `id` (an ended one changes nothing). */
  readonly stop: (id: ScreenSessionId) => void;
  /** Withdraw the request waiting, or put its failure away. */
  readonly cancel: () => void;
  readonly dismissEnded: () => void;
}

/** A request waiting: its id once the engine names it, and whether the user withdrew it. */
interface Pending {
  readonly device: string;
  id: ScreenSessionId | null;
  withdrawn: boolean;
}

const NONE: ScreenSessionsView = { sharing: null, viewing: [] };

/** How often the share bar's timer and the paused states refresh while a session runs. */
const TICK_MS = 1_000;

/** The screen event a bridge event carries, if it is one. */
function screenEvent(event: BridgeEvent): ScreenEvent | null {
  if (event.kind !== 'engine' || event.event.event !== 'screen_session') return null;
  // eslint-disable-next-line @typescript-eslint/no-unused-vars -- the tag stays behind
  const { event: tag, ...screen } = event.event;
  return screen;
}

/**
 * Screen sessions as this window shows them: loaded on each `screen_session`
 * event, and every second while one runs (the share bar's timer). With
 * `decoders`, also tells the engine once which codecs this viewer decodes.
 */
export function useScreen(port: CarrovaPort, decoders = false): ScreenController {
  const [sessions, setSessions] = useState(NONE);
  const [slow, setSlow] = useState<ReadonlySet<ScreenSessionId>>(new Set());
  const [asking, setAsking] = useState<ScreenAsking | null>(null);
  const [ended, setEnded] = useState<EndedView | null>(null);
  const request = useRef<Pending | null>(null);
  const latest = useRef(0);

  const reload = useCallback(() => {
    const ticket = ++latest.current;
    port.screenSessions(Date.now()).then(
      (view) => {
        if (ticket === latest.current) setSessions(view);
      },
      () => undefined,
    );
  }, [port]);

  useEffect(() => {
    if (!decoders) return;
    void decodableCodecs().then((codecs) => port.screenSetDecoders(codecs).catch(() => undefined));
  }, [port, decoders]);

  useEffect(() => {
    let live = true;
    let stop: (() => void) | null = null;
    const take = (screen: ScreenEvent) => {
      if (screen.kind === 'requested') {
        const waiting = request.current;
        if (waiting?.id === null && waiting.device === screen.device) {
          waiting.id = screen.id;
          if (waiting.withdrawn) port.screenStop(screen.id).catch(() => undefined);
        }
      } else if (screen.kind === 'quality') {
        setSlow((old) => {
          const next = new Set(old);
          if (screen.slow) next.add(screen.id);
          else next.delete(screen.id);
          return next;
        });
      } else if (screen.kind === 'ended') {
        port.screenEnded(screen.device, screen.role, screen.seconds, screen.reason).then(
          (note) => {
            if (live) setEnded(note);
          },
          () => undefined,
        );
      }
      reload();
    };
    void port
      .subscribe((event) => {
        const screen = screenEvent(event);
        if (screen !== null) take(screen);
      })
      .then((unsubscribe) => {
        if (live) stop = unsubscribe;
        else unsubscribe();
      });
    reload();
    return () => {
      live = false;
      stop?.();
    };
  }, [port, reload]);

  const running = sessions.sharing !== null || sessions.viewing.length > 0;
  useEffect(() => {
    if (!running) return;
    const timer = setInterval(reload, TICK_MS);
    return () => {
      clearInterval(timer);
    };
  }, [running, reload]);

  const ask = useCallback(
    (device: string, push: boolean) => {
      const mine: Pending = { device, id: null, withdrawn: false };
      request.current = mine;
      setAsking({ device, push, error: null });
      const started = push ? port.screenShare(device) : port.screenView(device);
      const settle = () => {
        const current = request.current === mine;
        if (current) request.current = null;
        return current && !mine.withdrawn;
      };
      started.then(
        (id) => {
          if (settle()) setAsking(null);
          // Withdrawn before the engine named it: it went live anyway, so end it.
          if (mine.withdrawn) port.screenStop(id).catch(() => undefined);
          reload();
        },
        (e: unknown) => {
          if (!settle()) return;
          const error = toBridgeError(e);
          setAsking(error.code === 'cancelled' ? null : { device, push, error });
        },
      );
    },
    [port, reload],
  );

  const cancel = useCallback(() => {
    setAsking(null);
    const waiting = request.current;
    if (waiting === null) return;
    // Withdrawn now if the engine named it, else as soon as it does (or it goes live).
    waiting.withdrawn = true;
    if (waiting.id !== null) port.screenStop(waiting.id).catch(() => undefined);
  }, [port]);

  return {
    sessions,
    slow,
    asking,
    ended,
    view: useCallback(
      (device: string) => {
        ask(device, false);
      },
      [ask],
    ),
    share: useCallback(
      (device: string) => {
        ask(device, true);
      },
      [ask],
    ),
    stop: useCallback(
      (id: ScreenSessionId) => {
        port.screenStop(id).then(reload, reload);
      },
      [port, reload],
    ),
    cancel,
    dismissEnded: useCallback(() => {
      setEnded(null);
    }, []),
  };
}
