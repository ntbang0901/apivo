import { beforeEach, expect, test } from 'vitest';
import { useSettings } from '@/state/settings';
import { fakeEngine } from '../../../tests/engine';
import { appSettings } from '../../../tests/world';
import { chooseKind } from './themes';

const start = (change: Parameters<typeof appSettings>[0]) =>
  useSettings.setState(appSettings(change), true);

beforeEach(() => {
  fakeEngine({ 'settings.change': () => null });
});

test('always using a dark theme and choosing light switches to the day theme instead of staying dark', () => {
  start({ theme: 'dark', fixedTheme: 'dracula', dayTheme: 'alucard' });
  chooseKind('light');
  expect(useSettings.getState()).toMatchObject({ theme: 'light', fixedTheme: 'alucard' });
});

test('choosing the side already in use keeps the current theme', () => {
  start({ theme: 'dark', fixedTheme: 'dracula' });
  chooseKind('dark');
  expect(useSettings.getState()).toMatchObject({ theme: 'dark', fixedTheme: 'dracula' });
});
