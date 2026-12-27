import type { AppSettings } from '@/engine/api';
import { changeSettings, useSettings } from '@/state/settings';
import { systemKind } from '@/state/theme';
import { DEFAULT_THEMES } from '@/styles/themeCss';
import { type Theme, type ThemeKind, themeById, themeFor, themeOr } from '@/styles/themes';

export const slotOf = (kind: ThemeKind) => (kind === 'light' ? 'dayTheme' : 'nightTheme');

export const chooseFixed = (theme: Theme): void =>
  changeSettings({ theme: theme.kind, fixedTheme: theme.id });

/** Luôn sáng hay luôn tối, bằng theme người dùng đã chọn cho phía đó. Đang ở phía đó rồi thì giữ nguyên. */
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
  // Chưa chọn phía nào thì lấy theo theme đang dùng, để bật lên không nhảy sang màu lạ. Đã chọn một
  // phía thì để yên cả hai, vì phía kia có thể cũng là ý người dùng.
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
