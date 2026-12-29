import { expect, it } from 'vitest';
import { THEMES, type ThemeSettings, themeFor } from './themes';

const settings = (change: Partial<ThemeSettings> = {}): ThemeSettings => ({
  theme: 'system',
  fixedTheme: '',
  dayTheme: 'ember-light',
  nightTheme: 'ember-dark',
  ...change,
});

it('there are twelve themes, the two orange defaults first', () => {
  expect(THEMES).toHaveLength(12);
  expect(THEMES.slice(0, 2).map(({ id }) => id)).toEqual(['ember-light', 'ember-dark']);
});

it('a light or dark setting from before themes stays light or dark, orange', () => {
  expect(themeFor(settings({ theme: 'light' }), 'dark').id).toBe('ember-light');
  expect(themeFor(settings({ theme: 'dark' }), 'light').id).toBe('ember-dark');
});

it('following the machine, day and night each have a theme', () => {
  const chosen = settings({ dayTheme: 'solarized-light', nightTheme: 'dracula' });
  expect(themeFor(chosen, 'light').id).toBe('solarized-light');
  expect(themeFor(chosen, 'dark').id).toBe('dracula');
});

it('a theme name this version lacks falls back to the default of the same light or dark', () => {
  const newer = settings({ theme: 'dark', fixedTheme: 'cua-ban-sau' });
  expect(themeFor(newer, 'light').id).toBe('ember-dark');
  const following = settings({ dayTheme: 'cua-ban-sau', nightTheme: '' });
  expect(themeFor(following, 'light').id).toBe('ember-light');
  expect(themeFor(following, 'dark').id).toBe('ember-dark');
});
