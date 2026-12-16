import type { Language } from '../bindings/Language';

/** Languages the app ships, in picker order. */
export const LANGUAGES = [
  'en',
  'ar',
  'zh',
  'fr',
  'ru',
  'es',
] as const satisfies readonly Language[];

/** Each language named in itself, so anyone can find theirs (never translated). */
export const NATIVE_NAME: Readonly<Record<Language, string>> = {
  en: 'English',
  ar: 'العربية',
  zh: '中文',
  fr: 'Français',
  ru: 'Русский',
  es: 'Español',
};

const isLanguage = (code: string): code is Language =>
  (LANGUAGES as readonly string[]).includes(code);

/** The saved language, else the first of the system's `preferred` languages the app ships, else English. */
export function resolveLanguage(saved: Language | null, preferred: readonly string[]): Language {
  if (saved !== null) return saved;
  const shipped = preferred.map((tag) => tag.split('-')[0]?.toLowerCase() ?? '').find(isLanguage);
  return shipped ?? 'en';
}

/** Arabic reads right to left. */
export const dirOf = (locale: string): 'ltr' | 'rtl' => (locale === 'ar' ? 'rtl' : 'ltr');
