import type { RefObject } from 'react';
import { useTranslation } from 'react-i18next';
import { Badge, Button } from '../../ui';
import './screen.css';

/** Another device's screen, live here: its picture, why it isn't moving, and End. */
export function Viewer({
  peerName,
  paused,
  slow,
  drawn,
  canvas,
  onEnd,
}: {
  readonly peerName: string;
  /** Its screen is locked: the sharer holds its frames. */
  readonly paused: boolean;
  /** The picture dropped quality for a slow network. */
  readonly slow: boolean;
  /** A picture has been drawn (until then: "Connecting…"). */
  readonly drawn: boolean;
  /** Where the picture is drawn. */
  readonly canvas: RefObject<HTMLCanvasElement | null>;
  readonly onEnd: () => void;
}) {
  const { t } = useTranslation();
  const name = { name: peerName };
  return (
    <section className="s-viewer" aria-label={t('screen.viewer.label', name)}>
      <div className="s-viewer__bar">
        <b>{peerName}</b>
        {slow && (
          <span role="status">
            <Badge tone="warning" icon="noNet">
              {t('screen.viewer.slow')}
            </Badge>
          </span>
        )}
        <span className="s-viewer__spacer" />
        <Button size="sm" onClick={onEnd}>
          {t('screen.viewer.end')}
        </Button>
      </div>
      <div className="s-viewer__stage">
        <canvas ref={canvas} role="img" aria-label={t('screen.viewer.picture', name)} />
        {(paused || !drawn) && (
          <div className="s-viewer__veil" role="status">
            {paused ? (
              <div>
                <b>{t('screen.viewer.pausedTitle', name)}</b>
                <p>{t('screen.viewer.pausedBody')}</p>
              </div>
            ) : (
              <p>{t('screen.viewer.connecting')}</p>
            )}
          </div>
        )}
      </div>
    </section>
  );
}
