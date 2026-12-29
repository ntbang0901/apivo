import type { AppSettings } from '@/engine/api';
import { changeSettings, useSettings } from '@/state/settings';
import { systemKind } from '@/state/theme';
import { DEFAULT_THEMES } from '@/styles/themeCss';
import { type Theme, type ThemeKind, themeById, themeFor, themeOr } from '@/styles/themes';

export const slotOf = (kind: ThemeKind) => (kind === 'light' ? 'dayTheme' : 'nightTheme');

export const chooseFixed = (theme: Theme): void =>
  changeSettings({ theme: theme.kind, fixedTheme: theme.id });

/**
 * Always light or always dark, with the theme the user chose for that side. Already on that side, keep it.
 */
export function chooseKind(kind: ThemeKind): void {
  const settings = useSettings.getState();
  const shown = themeFor(settings, systemKind());
  chooseFixed(shown.kind === kind ? shown : themeOr(settings[slotOf(kind)], kind));
}

export function followSystem(): void {
  const settings = useSettings.getState();
  if (settings.theme === 'system') return;
  const shown = themeFor(settings, settings.theme);
  const change: Partial<AppSettings> = { theme: 'system' };
  // With neither side chosen take the current theme, so turning it on does not jump to odd colors. Once a
  // side is chosen leave both, since the other may be the user's intent too.
  const isUntouched = (['light', 'dark'] as const).every(
    (kind) => settings[slotOf(kind)] === DEFAULT_THEMES[kind],
  );
  if (isUntouched) {
    for (const theme of [shown, themeById(shown.pair ?? '')]) {
      if (theme) change[slotOf(theme.kind)] = theme.id;
    }
  }
  changeSettings(change);
}
