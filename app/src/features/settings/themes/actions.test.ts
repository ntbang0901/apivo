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

test('đang theo máy, chọn theme cùng phía thì chỉ đổi phía đó và vẫn theo máy', () => {
  start({});
  chooseNow(theme('alucard'));
  expect(chosen()).toMatchObject({ theme: 'system', dayTheme: 'alucard', nightTheme: 'cam-toi' });
});

test('đang theo máy, chọn theme khác phía thì dùng nó luôn, không để chọn xong chẳng thấy gì', () => {
  start({});
  chooseNow(theme('dracula'));
  expect(chosen()).toEqual({
    theme: 'dark',
    fixedTheme: 'dracula',
    dayTheme: 'cam-sang',
    nightTheme: 'cam-toi',
  });
});

test('chuyển sang một theme thì giữ đúng theme đang thấy', () => {
  start({ dayTheme: 'solarized-sang' });
  keepOneTheme();
  expect(chosen()).toMatchObject({ theme: 'light', fixedTheme: 'solarized-sang' });
});

test('bật theo máy thì theme đang dùng và theme cặp của nó vào đúng phía', () => {
  start({ theme: 'dark', fixedTheme: 'dracula' });
  followSystem();
  expect(chosen()).toMatchObject({ theme: 'system', dayTheme: 'alucard', nightTheme: 'dracula' });
});

test('bật theo máy không đè lên theme ban ngày, ban đêm người dùng đã chọn', () => {
  start({ theme: 'dark', fixedTheme: 'dracula', dayTheme: 'suong-som', nightTheme: 'nord' });
  followSystem();
  expect(chosen()).toMatchObject({ theme: 'system', dayTheme: 'suong-som', nightTheme: 'nord' });
});

test('đang ban đêm, chuyển sang một theme rồi quay lại theo máy thì theme ban ngày không đổi', () => {
  start({ theme: 'dark', fixedTheme: 'dracula', nightTheme: 'dracula' });
  followSystem();
  expect(chosen()).toMatchObject({ theme: 'system', dayTheme: 'cam-sang', nightTheme: 'dracula' });
});
