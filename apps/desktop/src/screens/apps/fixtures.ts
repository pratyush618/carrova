import { NOW } from '../shared/fixtures';
import type { CatalogDetail, CatalogEntry, CatalogGroup, CatalogModel, TierFilter } from './model';

const DESCRIPTIONS: Readonly<Record<string, string>> = {
  git: 'Global config, ignore and attributes, and stored credentials.',
  vscode: 'Settings, keybindings, snippets and the extensions list.',
  nvim: 'init.lua, plugin list and spell files.',
  docker: 'CLI config and contexts.',
  zsh: 'Shell config, aliases and Oh My Zsh custom folder.',
};

const app = (
  id: string,
  glyph: string,
  name: string,
  tier: CatalogEntry['tier'],
  here: boolean,
  moves = 2,
  sensitive = 0,
): CatalogEntry => ({
  id,
  glyph,
  name,
  tier,
  here,
  description: DESCRIPTIONS[id] ?? 'Settings and config.',
  moves,
  sensitive,
});

const GIT = app('git', 'git', 'Git', 'verified', true, 2, 1);
const VSCODE = app('vscode', '{ }', 'VS Code', 'verified', true);
const VSCODIUM = app('vscodium', 'vsc', 'VSCodium', 'community', false);

/** Found here first, then the rest by category (as the catalogue lists them). */
const GROUPS: readonly CatalogGroup[] = [
  {
    category: null,
    total: 5,
    shown: [
      GIT,
      VSCODE,
      app('nvim', 'nv', 'Neovim', 'community', true, 3),
      app('docker', 'dk', 'Docker', 'verified', true),
      app('zsh', '$_', 'Zsh and Oh My Zsh', 'verified', true),
    ],
  },
  {
    category: 'dev-tools',
    total: 36,
    shown: [
      app('idea', 'jb', 'IntelliJ IDEA', 'community', false),
      VSCODIUM,
      app('cargo', 'car', 'Cargo', 'verified', false, 2, 1),
    ],
  },
  {
    category: 'shells',
    total: 11,
    shown: [app('tmux', 'tmx', 'tmux', 'verified', false)],
  },
];

const catalog = (
  filter: TierFilter,
  groups: readonly CatalogGroup[],
  extra: Partial<CatalogModel> = {},
): CatalogModel => ({
  now: NOW,
  filter,
  query: '',
  groups,
  selected: null,
  bundle: { updated: new Date(2026, 10, 6, 9, 0) },
  ...extra,
});

const vscodeDetail: CatalogDetail = {
  ...VSCODE,
  moves: [
    { id: 'user', label: 'Settings, keybindings and snippets', tag: 'suggested' },
    { id: 'extensions', label: 'Extensions list', tag: 'suggested' },
  ],
  leftOut: [
    { id: 'workspace', label: 'Workspace storage and history', tag: null },
    { id: 'extension-files', label: 'Extension files', tag: 'unmovable' },
  ],
};

export const catalogAll = catalog('all', GROUPS);
export const catalogCommunity = catalog(
  'community',
  GROUPS.map((g) => ({ ...g, shown: g.shown.filter((e) => e.tier === 'community') })),
);
export const catalogSelected = catalog('all', GROUPS, { selected: vscodeDetail });
export const catalogSearch = catalog(
  'all',
  [
    { category: null, total: 1, shown: [VSCODE] },
    { category: 'dev-tools', total: 1, shown: [VSCODIUM] },
  ],
  { query: 'vs' },
);

/** A sensitive app: its keys start off and say so. */
export const catalogSensitive = catalog('all', GROUPS, {
  selected: {
    ...app('ssh', '>_', 'SSH', 'verified', true, 2, 1),
    description: 'Server list, known hosts and keys.',
    moves: [
      { id: 'config', label: 'Server list and shortcuts', tag: 'suggested' },
      { id: 'keys', label: 'SSH keys', tag: 'sensitive' },
    ],
    leftOut: [{ id: 'agent', label: 'Agent socket', tag: 'unmovable' }],
  },
});
