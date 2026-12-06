import type { TFunction } from 'i18next';
import type { EngineCatalogEntry, RecipesStatus } from '../../engine/types';
import type {
  CatalogDetail,
  CatalogEntry,
  CatalogGroup,
  CatalogModel,
  RecipeItem,
  TierFilter,
} from '../../screens/apps/model';
import { visibleEntries } from '../../screens/apps/visibleEntries';
import type { HubStatus } from '../../ui';
import { appRef } from '../shared/paths';

/** Cards a category shows before "Show all" (two rows on a wide window). */
const ROWS_SHOWN = 8;

/** UI-only state of the catalogue page. */
export interface CatalogUi {
  readonly filter: TierFilter;
  readonly query: string;
  /** The app open in the detail pane. */
  readonly selected: string | null;
  /** Categories listed in full. */
  readonly expanded: readonly string[];
}

function itemTag(item: EngineCatalogEntry['items'][number]): RecipeItem['tag'] {
  if (item.unmovable) return 'unmovable';
  if (item.sensitive) return 'sensitive';
  return item.default ? 'suggested' : null;
}

const movesItem = (tag: RecipeItem['tag']) => tag === 'suggested' || tag === 'sensitive';

const entry = (e: EngineCatalogEntry): CatalogEntry => {
  const tags = e.items.map(itemTag);
  return {
    ...appRef(e.id, e.name),
    tier: e.tier,
    here: e.detected,
    description: e.description,
    moves: tags.filter(movesItem).length,
    sensitive: tags.filter((tag) => tag === 'sensitive').length,
  };
};

/** An app's items: suggested and sensitive ones move; the rest are left out. */
function detail(e: EngineCatalogEntry): CatalogDetail {
  const items = e.items.map((item) => ({ id: item.id, label: item.label, tag: itemTag(item) }));
  return {
    ...entry(e),
    moves: items.filter((item) => movesItem(item.tag)),
    leftOut: items.filter((item) => !movesItem(item.tag)),
  };
}

/**
 * Matching apps: every one found on this computer first, then the others by
 * category, in the order categories first appear. A search lists every match.
 */
function groups(entries: readonly EngineCatalogEntry[], ui: CatalogUi): CatalogGroup[] {
  const visible = visibleEntries(entries, ui.filter, ui.query);
  const found = visible.filter((e) => e.detected);
  const byCategory = new Map<string, EngineCatalogEntry[]>();
  for (const e of visible.filter((e) => !e.detected)) {
    byCategory.set(e.category, [...(byCategory.get(e.category) ?? []), e]);
  }
  const everything = ui.query.trim() !== '';
  const here: CatalogGroup[] =
    found.length > 0 ? [{ category: null, total: found.length, shown: found.map(entry) }] : [];
  return [
    ...here,
    ...[...byCategory].map(([category, all]) => ({
      category,
      total: all.length,
      shown: (everything || ui.expanded.includes(category) ? all : all.slice(0, ROWS_SHOWN)).map(
        entry,
      ),
    })),
  ];
}

/** The catalogue list and detail, with the bundle's build time when it came signed. */
export function catalogModel(
  entries: readonly EngineCatalogEntry[],
  status: RecipesStatus | null,
  ui: CatalogUi,
  now: Date,
): CatalogModel {
  const created = status === null || status.origin.kind === 'dev_dir' ? null : status.created;
  const selected = entries.find((e) => e.id === ui.selected);
  return {
    now,
    filter: ui.filter,
    query: ui.query,
    groups: groups(entries, ui),
    selected: selected === undefined ? null : detail(selected),
    bundle: { updated: created === null ? null : new Date(created * 1000) },
  };
}

/** The sidebar foot: whether the recipes in use are signed, which list, how many apps. */
export function bundleStatus(status: RecipesStatus | null, t: TFunction): HubStatus | null {
  if (status === null) return null;
  const apps = t('count.apps', {
    count: status.verified + status.community + status.unverified,
  });
  return status.origin.kind === 'dev_dir'
    ? { title: t('apps.bundle.unsigned'), tone: 'warning', detail: t('apps.bundle.dev', { apps }) }
    : {
        title: t('apps.bundle.signed'),
        tone: 'success',
        detail: t('apps.bundle.list', { version: status.origin.version, apps }),
      };
}
