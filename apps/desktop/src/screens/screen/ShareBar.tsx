import { useTranslation } from 'react-i18next';
import type { ShareBarView } from '../../bindings/ShareBarView';
import { Button } from '../../ui';
import './screen.css';

/**
 * The indicator while another device sees this screen: who, for how long
 * (or paused while locked), what it can see, and Stop. Never hidden.
 */
export function ShareBar({
  bar,
  onStop,
  ownWindow = false,
}: {
  readonly bar: ShareBarView;
  readonly onStop: () => void;
  /** In its own always-on-top window: the bar fills it instead of floating over a page. */
  readonly ownWindow?: boolean;
}) {
  const { t } = useTranslation();
  const name = { name: bar.peer_name };
  return (
    <section
      className={ownWindow ? 's-sharebar s-sharebar--window' : 's-sharebar'}
      aria-label={t('screen.bar.viewing', name)}
    >
      <span className="s-sharebar__rec" aria-hidden="true" />
      <div className="s-sharebar__text">
        {/* Only the status is announced: the ticking timer outside it doesn't re-read the bar. */}
        <span role="status">
          <b>{t('screen.bar.viewing', name)}</b>
          {bar.paused && ` · ${t('screen.bar.paused')}`}
        </span>
        {!bar.paused && <span className="s-sharebar__timer"> · {bar.elapsed}</span>}
        <span className="s-sharebar__note">{t(`screen.bar.note.${bar.note}`, name)}</span>
      </div>
      <Button size="sm" kind="danger" onClick={onStop}>
        {t('screen.bar.stop')}
      </Button>
    </section>
  );
}
