import { describe, expect, it } from 'vitest';
import { dirOf, resolveLanguage } from '@/i18n/languages';

describe('resolveLanguage', () => {
  it('keeps the saved language over the system', () => {
    expect(resolveLanguage('ar', ['fr-FR'])).toBe('ar');
  });

  it('follows the first system language the app ships', () => {
    expect(resolveLanguage(null, ['de-DE', 'es-MX', 'fr'])).toBe('es');
    expect(resolveLanguage(null, ['zh-Hans-CN'])).toBe('zh');
    expect(resolveLanguage(null, ['RU'])).toBe('ru');
  });

  it('falls back to English', () => {
    expect(resolveLanguage(null, ['de-DE', 'ja'])).toBe('en');
    expect(resolveLanguage(null, [])).toBe('en');
  });
});

describe('dirOf', () => {
  it('reads Arabic right to left and the rest left to right', () => {
    expect(dirOf('ar')).toBe('rtl');
    expect(['en', 'zh', 'fr', 'ru', 'es'].map(dirOf)).toEqual(Array(5).fill('ltr'));
  });
});
