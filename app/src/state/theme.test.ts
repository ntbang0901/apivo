import { readFileSync } from 'node:fs';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { platform } from '@/platform';
import { appSettings } from '../../tests/world';
import { applyTheme, previewTheme } from './theme';

let isDark = false;
const listeners = new Set<() => void>();

/** Switches the machine's light or dark as the operating system does. */
function turn(dark: boolean): void {
  isDark = dark;
  for (const listener of listeners) listener();
}

const worn = () => document.documentElement.dataset.theme;

/** Runs the very boot snippet the page runs before drawing. */
function reload(): string | undefined {
  delete document.documentElement.dataset.theme;
  new Function(readFileSync('public/theme-boot.js', 'utf8'))();
  return worn();
}

beforeEach(async () => {
  isDark = false;
  localStorage.clear();
  window.matchMedia = (query: string) =>
    ({
      get matches() {
        return query.includes('color-scheme') && isDark;
      },
      addEventListener: (_: string, listener: () => void) => listeners.add(listener),
      removeEventListener: (_: string, listener: () => void) => listeners.delete(listener),
    }) as unknown as MediaQueryList;
  // The app's listener registers on module load, so reload after `matchMedia` exists.
  vi.resetModules();
});

afterEach(() => {
  listeners.clear();
  previewTheme(null);
});

test('following the machine, a light or dark change applies at once', async () => {
  const theme = await import('./theme');
  theme.applyTheme(appSettings({ dayTheme: 'alucard', nightTheme: 'dracula' }));
  expect(worn()).toBe('alucard');
  turn(true);
  expect(worn()).toBe('dracula');
  turn(false);
  expect(worn()).toBe('alucard');
});

test('with a single theme a machine change does nothing', async () => {
  const theme = await import('./theme');
  theme.applyTheme(appSettings({ theme: 'dark', fixedTheme: 'nord' }));
  turn(true);
  turn(false);
  expect(worn()).toBe('nord');
});

test("the system window frame follows the theme's light or dark; following the machine it is left to the machine", () => {
  const told = vi.spyOn(platform, 'setTheme').mockImplementation(() => {});
  applyTheme(appSettings({ theme: 'light', fixedTheme: 'solarized-light' }));
  applyTheme(appSettings({ theme: 'dark', fixedTheme: 'cua-ban-sau' }));
  applyTheme(appSettings());
  expect(told.mock.calls).toEqual([['light'], ['dark'], ['system']]);
});

test('ending a preview returns to the chosen theme, even if settings changed meanwhile', () => {
  applyTheme(appSettings({ theme: 'dark', fixedTheme: 'nord' }));
  previewTheme('dracula');
  expect(worn()).toBe('dracula');
  applyTheme(appSettings({ theme: 'dark', fixedTheme: 'indigo-cloth' }));
  expect(worn()).toBe('dracula');
  previewTheme(null);
  expect(worn()).toBe('indigo-cloth');
});

test('choosing the previewed theme ends the preview, and later settings changes apply', () => {
  applyTheme(appSettings({ theme: 'dark', fixedTheme: 'nord' }));
  previewTheme('dracula');
  applyTheme(appSettings({ theme: 'dark', fixedTheme: 'dracula' }));
  applyTheme(appSettings({ theme: 'dark', fixedTheme: 'indigo-cloth' }));
  expect(worn()).toBe('indigo-cloth');
});

test("the machine switching light or dark during a preview returns to the new side's theme", async () => {
  const theme = await import('./theme');
  theme.applyTheme(appSettings({ dayTheme: 'alucard', nightTheme: 'dracula' }));
  theme.previewTheme('nord');
  turn(true);
  expect(worn()).toBe('dracula');
});

test('reopening the app wears the right theme at once, before settings are read', async () => {
  const theme = await import('./theme');
  theme.applyTheme(appSettings({ theme: 'dark', fixedTheme: 'dracula' }));
  expect(reload()).toBe('dracula');
  theme.applyTheme(appSettings({ dayTheme: 'alucard', nightTheme: 'nord' }));
  expect(reload()).toBe('alucard');
  turn(true);
  expect(reload()).toBe('nord');
});

test('a preview is not remembered for next time', () => {
  applyTheme(appSettings({ theme: 'dark', fixedTheme: 'nord' }));
  previewTheme('dracula');
  expect(reload()).toBe('nord');
});

test('with nothing remembered, or a broken value, CSS picks the default theme', () => {
  expect(reload()).toBeUndefined();
  localStorage.setItem('s1post.theme', '{hỏng');
  expect(reload()).toBeUndefined();
});

test('a theme remembered under its old id is worn under the new one on the first start', () => {
  localStorage.setItem('s1post.theme', JSON.stringify({ day: 'suong-som', night: 'vai-cham' }));
  expect(reload()).toBe('morning-mist');
  turn(true);
  expect(reload()).toBe('indigo-cloth');
  localStorage.setItem('s1post.theme', JSON.stringify({ fixed: 'neon-than' }));
  expect(reload()).toBe('neon-charcoal');
});
