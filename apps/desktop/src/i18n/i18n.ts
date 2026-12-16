import i18next from 'i18next';
import { initReactI18next } from 'react-i18next';
import { ar } from './ar';
import { en } from './en';
import { es } from './es';
import { fr } from './fr';
import { LANGUAGES } from './languages';
import { PSEUDO_LOCALE, pseudoLocalize } from './pseudo';
import { ru } from './ru';
import { zh } from './zh';

/** Locales the app ships. The pseudo-locale exists for layout and coverage testing. */
export const LOCALES = [...LANGUAGES, PSEUDO_LOCALE] as const;
export type Locale = (typeof LOCALES)[number];

/** The app's i18next instance, wired into react-i18next. */
export const i18n = i18next.createInstance();

void i18n.use(initReactI18next).init({
  lng: 'en',
  fallbackLng: 'en',
  supportedLngs: LOCALES,
  // shortcut: every catalogue is bundled up front; lazy-load them if many more languages come.
  resources: {
    en: { translation: en },
    ar: { translation: ar },
    zh: { translation: zh },
    fr: { translation: fr },
    ru: { translation: ru },
    es: { translation: es },
    [PSEUDO_LOCALE]: { translation: pseudoLocalize(en) },
  },
  // React escapes output; double-escaping would show entities.
  interpolation: { escapeValue: false },
  returnNull: false,
  initAsync: false,
});
