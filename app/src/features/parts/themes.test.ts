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

test('đang luôn dùng một theme tối mà chọn sáng thì sang theme ban ngày, không đứng lại ở theme tối', () => {
  start({ theme: 'dark', fixedTheme: 'dracula', dayTheme: 'alucard' });
  chooseKind('light');
  expect(useSettings.getState()).toMatchObject({ theme: 'light', fixedTheme: 'alucard' });
});

test('chọn lại đúng phía đang dùng thì theme đang mặc giữ nguyên', () => {
  start({ theme: 'dark', fixedTheme: 'dracula' });
  chooseKind('dark');
  expect(useSettings.getState()).toMatchObject({ theme: 'dark', fixedTheme: 'dracula' });
});
