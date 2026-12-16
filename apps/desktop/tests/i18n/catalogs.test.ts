import { describe, expect, it } from 'vitest';
import { flatten } from '@/i18n/catalog';
import { en } from '@/i18n/en';
import { i18n } from '@/i18n/i18n';
import { LANGUAGES } from '@/i18n/languages';

const PLURAL = /_(zero|one|two|few|many|other)$/;
const placeholders = (s: string): string[] =>
  (s.match(/\{\{[^}]+\}\}|<\/?[\w-]+\s*\/?>/g) ?? []).sort();
const english = new Map(flatten(en));
/** `count.apps_one` → `count.apps`; plain keys stay as they are. */
const stem = (key: string): string => key.replace(PLURAL, '');
const pluralStems = new Set([...english.keys()].filter((k) => PLURAL.test(k)).map(stem));

describe.each(LANGUAGES.filter((l) => l !== 'en'))('%s catalogue', (lang) => {
  const messages = new Map(
    flatten(i18n.getResourceBundle(lang, 'translation') as Parameters<typeof flatten>[0]),
  );
  const categories = new Intl.PluralRules(lang).resolvedOptions().pluralCategories;

  it('has every English message and nothing else', () => {
    const want = new Set([...english.keys()].filter((k) => !PLURAL.test(k)));
    const have = new Set([...messages.keys()].filter((k) => !PLURAL.test(k)));
    expect([...want].filter((k) => !have.has(k))).toEqual([]);
    expect([...have].filter((k) => !want.has(k))).toEqual([]);
  });

  it(`has exactly the plural forms ${lang} uses`, () => {
    // i18next also takes `_zero` for a count of 0 in every language, where English has one.
    const forms = (s: string) =>
      english.has(`${s}_zero`) && !categories.includes('zero')
        ? [...categories, 'zero']
        : categories;
    const want = [...pluralStems].flatMap((s) => forms(s).map((c) => `${s}_${c}`)).sort();
    const have = [...messages.keys()].filter((k) => PLURAL.test(k)).sort();
    expect(have).toEqual(want);
  });

  it('keeps every interpolation and markup tag', () => {
    for (const [key, message] of messages) {
      const source = english.get(key) ?? english.get(`${stem(key)}_other`) ?? '';
      // A plural form may spell the count out ("one app", Arabic's dual).
      const drop = (tags: string[]) =>
        PLURAL.test(key) ? tags.filter((t) => t !== '{{count}}') : tags;
      expect(drop(placeholders(message)), key).toEqual(drop(placeholders(source)));
    }
  });

  it('has no empty messages', () => {
    expect([...messages].filter(([, m]) => m.trim() === '').map(([k]) => k)).toEqual([]);
  });
});
