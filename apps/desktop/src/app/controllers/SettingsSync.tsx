import { useEffect } from 'react';
import { dirOf, resolveLanguage } from '../../i18n/languages';
import { usePreferences } from '../../preferences/preferences';
import { useControllers } from './Controllers';

/** Applies the saved theme, motion and language choice to the document; renders nothing. */
export function SettingsSync() {
  const { settings } = useControllers();
  const { update } = usePreferences();
  const theme = settings.settings?.theme ?? null;
  const reduce = settings.settings?.reduce_motion === true;
  const language = settings.settings?.language ?? null;
  useEffect(() => {
    const locale = resolveLanguage(language, navigator.languages);
    update({ theme: theme ?? 'system', reduceMotion: reduce, locale, dir: dirOf(locale) });
  }, [update, theme, reduce, language]);
  return null;
}
