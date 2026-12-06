import { useTranslation } from 'react-i18next';
import { AppGlyph, Marked } from '../../ui';
import { cx } from '../../ui/cx';
import type { CatalogEntry } from './model';
import { TierBadge } from './TierBadge';

/** One app in the catalogue: what its recipe covers, how much moves, and anything unusual. */
export function AppCard({
  entry,
  query,
  selected,
  onSelect,
}: {
  readonly entry: CatalogEntry;
  readonly query: string;
  readonly selected: boolean;
  readonly onSelect: () => void;
}) {
  const { t } = useTranslation();
  return (
    <li>
      <button
        type="button"
        className={cx('s-app', selected && 'is-sel')}
        aria-pressed={selected}
        onClick={onSelect}
      >
        <span className="s-app__head">
          <AppGlyph glyph={entry.glyph} size="sm" />
          <span className="s-app__name">
            <Marked text={entry.name} query={query} />
          </span>
          {entry.tier !== 'verified' && <TierBadge tier={entry.tier} />}
        </span>
        {entry.description !== '' && <span className="s-app__desc">{entry.description}</span>}
        <span className="s-app__foot">
          {t('apps.items', { count: entry.moves })}
          {entry.sensitive > 0 && (
            <span className="s-app__sensitive">
              {' · '}
              {t('apps.sensitiveCount', { count: entry.sensitive })}
            </span>
          )}
        </span>
      </button>
    </li>
  );
}
