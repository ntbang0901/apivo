import { expect, it } from 'vitest';
import { THEMES, type ThemeSettings, themeFor } from './themes';

const settings = (change: Partial<ThemeSettings> = {}): ThemeSettings => ({
  theme: 'system',
  fixedTheme: '',
  dayTheme: 'cam-sang',
  nightTheme: 'cam-toi',
  ...change,
});

it('có mười hai theme, hai theme mặc định màu cam đứng đầu', () => {
  expect(THEMES).toHaveLength(12);
  expect(THEMES.slice(0, 2).map(({ id }) => id)).toEqual(['cam-sang', 'cam-toi']);
});

it('cài đặt sáng hay tối từ trước khi có theme thì vẫn sáng hay tối, màu cam', () => {
  expect(themeFor(settings({ theme: 'light' }), 'dark').id).toBe('cam-sang');
  expect(themeFor(settings({ theme: 'dark' }), 'light').id).toBe('cam-toi');
});

it('theo máy thì ban ngày và ban đêm mỗi bên một theme', () => {
  const chosen = settings({ dayTheme: 'solarized-sang', nightTheme: 'dracula' });
  expect(themeFor(chosen, 'light').id).toBe('solarized-sang');
  expect(themeFor(chosen, 'dark').id).toBe('dracula');
});

it('tên theme bản này không có thì dùng mặc định cùng sáng tối', () => {
  const newer = settings({ theme: 'dark', fixedTheme: 'cua-ban-sau' });
  expect(themeFor(newer, 'light').id).toBe('cam-toi');
  const following = settings({ dayTheme: 'cua-ban-sau', nightTheme: '' });
  expect(themeFor(following, 'light').id).toBe('cam-sang');
  expect(themeFor(following, 'dark').id).toBe('cam-toi');
});
