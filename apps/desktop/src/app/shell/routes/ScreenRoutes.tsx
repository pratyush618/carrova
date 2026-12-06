import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { ViewerView } from '../../../bindings/ViewerView';
import { errorText } from '../../../engine/errors';
import { useHost } from '../../../engine/host';
import { usePort } from '../../../engine/port';
import { useScreen } from '../../../flows/screen/useScreen';
import { useViewerStream } from '../../../flows/screen/useViewerStream';
import { EndedNote } from '../../../screens/screen/EndedNote';
import { ShareBar } from '../../../screens/screen/ShareBar';
import { Viewer } from '../../../screens/screen/Viewer';
import { Toast } from '../../../ui';
import { useControllers } from '../../controllers/Controllers';

/** Session `view`'s picture, drawn as its frames arrive. */
function LiveViewer({
  view,
  slow,
  onEnd,
}: {
  readonly view: ViewerView;
  readonly slow: boolean;
  readonly onEnd: () => void;
}) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const drawn = useViewerStream(usePort(), view.id, canvas);
  return (
    <Viewer
      peerName={view.peer_name}
      paused={view.paused}
      slow={slow}
      drawn={drawn}
      canvas={canvas}
      onEnd={onEnd}
    />
  );
}

/**
 * Screen sharing over any page of the app's window: the request waiting (or
 * why it failed) and the end note; and, where the app opens no windows of
 * their own for them (the browser build, a phone), the share bar and the viewer.
 */
export function ScreenLayer({ phone = false }: { readonly phone?: boolean }) {
  const { t } = useTranslation();
  const { screen, linked } = useControllers();
  const { screenWindows = false } = useHost();
  const inApp = phone || !screenWindows;
  const { sessions, asking, ended } = screen;
  const name = (id: string) =>
    linked.devices.find((d) => d.id === id)?.name ?? t('ecosystem.unknownDevice');
  // One viewer at a time here (a window each where the app opens them).
  const viewing = sessions.viewing[0];
  return (
    <>
      {inApp && sessions.sharing !== null && (
        <ShareBar
          bar={sessions.sharing}
          onStop={() => {
            if (sessions.sharing !== null) screen.stop(sessions.sharing.id);
          }}
        />
      )}
      {inApp && viewing !== undefined && (
        <LiveViewer
          key={viewing.id}
          view={viewing}
          slow={screen.slow.has(viewing.id)}
          onEnd={() => {
            screen.stop(viewing.id);
          }}
        />
      )}
      {asking !== null &&
        (asking.error === null ? (
          <Toast icon="eye" dismissLabel={t('screen.asking.cancel')} onDismiss={screen.cancel}>
            {t(
              asking.push
                ? phone
                  ? 'screen.asking.sharePhone'
                  : 'screen.asking.share'
                : 'screen.asking.view',
              {
                name: name(asking.device),
              },
            )}
          </Toast>
        ) : (
          <Toast icon="warn" onDismiss={screen.cancel}>
            {errorText(asking.error, t).title}
          </Toast>
        ))}
      {ended !== null && <EndedNote ended={ended} onDismiss={screen.dismissEnded} />}
    </>
  );
}

/** The share bar's own always-on-top window (opened and closed by the app). */
export function ShareBarWindowRoute() {
  const screen = useScreen(usePort());
  const { sharing } = screen.sessions;
  if (sharing === null) return null;
  return (
    <ShareBar
      ownWindow
      bar={sharing}
      onStop={() => {
        screen.stop(sharing.id);
      }}
    />
  );
}

/** A viewer's own window: session `id`'s picture; it closes itself once the session ends. */
export function ViewerWindowRoute({ id }: { readonly id: number }) {
  const screen = useScreen(usePort());
  const { closeWindow } = useHost();
  const view = screen.sessions.viewing.find((v) => v.id === id);
  // Shown once, then gone from the list: the session ended.
  const [seen, setSeen] = useState(false);
  if (view !== undefined && !seen) setSeen(true);
  const over = seen && view === undefined;
  useEffect(() => {
    if (over) void closeWindow?.();
  }, [over, closeWindow]);
  if (view === undefined) return null;
  return (
    <LiveViewer
      view={view}
      slow={screen.slow.has(id)}
      onEnd={() => {
        screen.stop(id);
      }}
    />
  );
}
