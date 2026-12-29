import { beforeEach, expect, test } from 'vitest';
import { followSystem } from '@/features/parts/themes';
import { useSettings } from '@/state/settings';
import { themeById } from '@/styles/themes';
import { fakeEngine } from '../../../../tests/engine';
import { appSettings } from '../../../../tests/world';
import { chooseNow, keepOneTheme } from './actions';

const theme = (id: string) => themeById(id) as NonNullable<ReturnType<typeof themeById>>;
const chosen = () => {
  const { theme, fixedTheme, dayTheme, nightTheme } = useSettings.getState();
  return { theme, fixedTheme, dayTheme, nightTheme };
};
const start = (change: Parameters<typeof appSettings>[0]) =>
  useSettings.setState(appSettings(change), true);

beforeEach(() => {
  fakeEngine({ 'settings.change': () => null });
});

test('following the machine, a theme of the same side changes that side and keeps following', () => {
  start({});
  chooseNow(theme('alucard'));
  expect(chosen()).toMatchObject({
    theme: 'system',
    dayTheme: 'alucard',
    nightTheme: 'ember-dark',
  });
});

test('following the machine, a theme of the other side is used at once, so picking is never invisible', () => {
  start({});
  chooseNow(theme('dracula'));
  expect(chosen()).toEqual({
    theme: 'dark',
    fixedTheme: 'dracula',
    dayTheme: 'ember-light',
    nightTheme: 'ember-dark',
  });
});

test('switching to one theme keeps exactly the one seen', () => {
  start({ dayTheme: 'solarized-light' });
  keepOneTheme();
  expect(chosen()).toMatchObject({ theme: 'light', fixedTheme: 'solarized-light' });
});

test('turning on follow-the-machine puts the current theme and its pair on their sides', () => {
  start({ theme: 'dark', fixedTheme: 'dracula' });
  followSystem();
  expect(chosen()).toMatchObject({ theme: 'system', dayTheme: 'alucard', nightTheme: 'dracula' });
});

test('turning it on does not overwrite day and night themes already chosen', () => {
  start({ theme: 'dark', fixedTheme: 'dracula', dayTheme: 'morning-mist', nightTheme: 'nord' });
  followSystem();
  expect(chosen()).toMatchObject({ theme: 'system', dayTheme: 'morning-mist', nightTheme: 'nord' });
});

test('at night, switching to one theme then back to following keeps the day theme', () => {
  start({ theme: 'dark', fixedTheme: 'dracula', nightTheme: 'dracula' });
  followSystem();
  expect(chosen()).toMatchObject({
    theme: 'system',
    dayTheme: 'ember-light',
    nightTheme: 'dracula',
  });
});
