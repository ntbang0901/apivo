/** Các theme của app. File JSON trong `themes/` là nơi duy nhất ghi màu. */
import { currentLanguage } from '@/i18n';
import { DEFAULT_THEMES } from './themeCss';

export type ThemeKind = 'light' | 'dark';

export interface Theme {
  /** Nằm trong cài đặt của người dùng, nên đã phát hành thì không đổi. */
  id: string;
  name: { vi: string; en: string };
  kind: ThemeKind;
  /** Theme cùng bộ ở phía sáng tối còn lại. */
  pair: string | null;
  order: number;
  highContrast: boolean;
  colors: Record<string, string>;
  /** Màu thay vào khi hệ điều hành bật tăng tương phản. */
  moreContrast: Record<string, string>;
}

const files = import.meta.glob<Theme>('./themes/*.json', { eager: true, import: 'default' });

export const THEMES: Theme[] = Object.values(files).toSorted((a, b) => a.order - b.order);

export const themeName = (theme: Theme): string => theme.name[currentLanguage()];

export const otherKind = (kind: ThemeKind): ThemeKind => (kind === 'light' ? 'dark' : 'light');

export const themeById = (id: string): Theme | undefined => THEMES.find((one) => one.id === id);

/** Theme mang ID này. Không có trong bản đang chạy thì lấy theme mặc định cùng sáng tối. */
export const themeOr = (id: string, kind: ThemeKind): Theme =>
  themeById(id) ?? (themeById(DEFAULT_THEMES[kind]) as Theme);

/** Phần cài đặt quyết định app mặc theme nào. */
export interface ThemeSettings {
  /** `system` là theo máy, còn lại là luôn dùng `fixedTheme`. */
  theme: 'system' | ThemeKind;
  fixedTheme: string;
  dayTheme: string;
  nightTheme: string;
}

export function themeFor(settings: ThemeSettings, system: ThemeKind): Theme {
  const { theme } = settings;
  if (theme === 'light' || theme === 'dark') return themeOr(settings.fixedTheme, theme);
  return themeOr(system === 'dark' ? settings.nightTheme : settings.dayTheme, system);
}
