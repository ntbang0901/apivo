import { readFileSync } from 'node:fs';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { platform } from '@/platform';
import { appSettings } from '../../tests/world';
import { applyTheme, previewTheme } from './theme';

let isDark = false;
const listeners = new Set<() => void>();

/** Đổi sáng tối của máy như hệ điều hành làm. */
function turn(dark: boolean): void {
  isDark = dark;
  for (const listener of listeners) listener();
}

const worn = () => document.documentElement.dataset.theme;

/** Chạy đúng đoạn khởi động mà trang chạy trước khi vẽ. */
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
  // Bộ nghe của app đăng ký lúc nạp module, nên phải nạp lại sau khi có `matchMedia`.
  vi.resetModules();
});

afterEach(() => {
  listeners.clear();
  previewTheme(null);
});

test('theo máy thì máy đổi sáng tối là app đổi theo ngay', async () => {
  const theme = await import('./theme');
  theme.applyTheme(appSettings({ dayTheme: 'alucard', nightTheme: 'dracula' }));
  expect(worn()).toBe('alucard');
  turn(true);
  expect(worn()).toBe('dracula');
  turn(false);
  expect(worn()).toBe('alucard');
});

test('một theme thì máy đổi sáng tối không đổi gì', async () => {
  const theme = await import('./theme');
  theme.applyTheme(appSettings({ theme: 'dark', fixedTheme: 'nord' }));
  turn(true);
  turn(false);
  expect(worn()).toBe('nord');
});

test('khung cửa sổ của hệ điều hành theo sáng tối của theme, theo máy thì để máy lo', () => {
  const told = vi.spyOn(platform, 'setTheme').mockImplementation(() => {});
  applyTheme(appSettings({ theme: 'light', fixedTheme: 'solarized-light' }));
  applyTheme(appSettings({ theme: 'dark', fixedTheme: 'cua-ban-sau' }));
  applyTheme(appSettings());
  expect(told.mock.calls).toEqual([['light'], ['dark'], ['system']]);
});

test('xem thử rồi thôi thì về đúng theme đang chọn, kể cả khi cài đặt đổi giữa chừng', () => {
  applyTheme(appSettings({ theme: 'dark', fixedTheme: 'nord' }));
  previewTheme('dracula');
  expect(worn()).toBe('dracula');
  applyTheme(appSettings({ theme: 'dark', fixedTheme: 'indigo-cloth' }));
  expect(worn()).toBe('dracula');
  previewTheme(null);
  expect(worn()).toBe('indigo-cloth');
});

test('chọn đúng theme đang xem thử thì hết xem thử, từ đó cài đặt đổi là đổi theo', () => {
  applyTheme(appSettings({ theme: 'dark', fixedTheme: 'nord' }));
  previewTheme('dracula');
  applyTheme(appSettings({ theme: 'dark', fixedTheme: 'dracula' }));
  applyTheme(appSettings({ theme: 'dark', fixedTheme: 'indigo-cloth' }));
  expect(worn()).toBe('indigo-cloth');
});

test('máy đổi sáng tối giữa lúc xem thử thì về theme của phía mới', async () => {
  const theme = await import('./theme');
  theme.applyTheme(appSettings({ dayTheme: 'alucard', nightTheme: 'dracula' }));
  theme.previewTheme('nord');
  turn(true);
  expect(worn()).toBe('dracula');
});

test('mở lại app thì mặc đúng theme ngay, trước khi đọc được cài đặt', async () => {
  const theme = await import('./theme');
  theme.applyTheme(appSettings({ theme: 'dark', fixedTheme: 'dracula' }));
  expect(reload()).toBe('dracula');
  theme.applyTheme(appSettings({ dayTheme: 'alucard', nightTheme: 'nord' }));
  expect(reload()).toBe('alucard');
  turn(true);
  expect(reload()).toBe('nord');
});

test('xem thử không được nhớ cho lần mở sau', () => {
  applyTheme(appSettings({ theme: 'dark', fixedTheme: 'nord' }));
  previewTheme('dracula');
  expect(reload()).toBe('nord');
});

test('chưa có gì để nhớ, hay chữ đã nhớ bị hỏng, thì để CSS chọn theme mặc định', () => {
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
