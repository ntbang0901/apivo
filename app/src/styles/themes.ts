/** The app's themes. The JSON files in `themes/` are the only place colors are written. */
import { currentLanguage } from '@/i18n';
import { DEFAULT_THEMES } from './themeCss';

export type ThemeKind = 'light' | 'dark';

export interface Theme {
  /** Stored in users' settings, so once released it does not change. */
  id: string;
  name: { vi: string; en: string };
  kind: ThemeKind;
  /** The theme of the same set on the other light or dark side. */
  pair: string | null;
  order: number;
  highContrast: boolean;
  colors: Record<string, string>;
  /** Colors replacing these when the system increases contrast. */
  moreContrast: Record<string, string>;
}

const files = import.meta.glob<Theme>('./themes/*.json', { eager: true, import: 'default' });

export const THEMES: Theme[] = Object.values(files).toSorted((a, b) => a.order - b.order);

export const themeName = (theme: Theme): string => theme.name[currentLanguage()];

export const otherKind = (kind: ThemeKind): ThemeKind => (kind === 'light' ? 'dark' : 'light');

export const themeById = (id: string): Theme | undefined => THEMES.find((one) => one.id === id);

/** The theme with this ID. Missing from the running build, take the default of the same light or dark. */
export const themeOr = (id: string, kind: ThemeKind): Theme =>
  themeById(id) ?? (themeById(DEFAULT_THEMES[kind]) as Theme);

/** The part of settings deciding which theme the app wears. */
export interface ThemeSettings {
  /** `system` follows the machine, otherwise always `fixedTheme`. */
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
