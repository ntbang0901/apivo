import type { AppSettings } from '@/engine/api';
import { t } from '@/i18n';
import { changeSettings, useSettings } from '@/state/settings';
import { systemKind } from '@/state/theme';
import { DEFAULT_THEMES } from '@/styles/themeCss';
import { type Theme, type ThemeKind, themeById, themeFor, themeName } from '@/styles/themes';
import { toast } from '@/ui/toast';

const slotOf = (kind: ThemeKind) => (kind === 'light' ? 'dayTheme' : 'nightTheme');

export const chooseSlot = (theme: Theme): void =>
  changeSettings({ [slotOf(theme.kind)]: theme.id });

export const chooseFixed = (theme: Theme): void =>
  changeSettings({ theme: theme.kind, fixedTheme: theme.id });

/**
 * Dùng ngay một theme, cho bảng lệnh. Đang theo máy mà theme cùng phía với máy thì chỉ đổi theme của
 * phía đó; khác phía thì phải thôi theo máy, nếu không chọn xong chẳng thấy gì đổi.
 */
export function chooseNow(theme: Theme): void {
  const follows = useSettings.getState().theme === 'system';
  if (follows && theme.kind === systemKind()) {
    chooseSlot(theme);
    return;
  }
  chooseFixed(theme);
  if (!follows) return;
  toast(t('Đang dùng {name} cả ngày lẫn đêm', { name: themeName(theme) }), {
    description: t('Theme này không cùng sáng tối với máy, nên app thôi đổi theo máy.'),
    action: { label: t('Theo máy lại'), run: () => changeSettings({ theme: 'system' }) },
  });
}

/** Giữ nguyên theme đang thấy, từ giờ máy đổi sáng tối cũng không đổi. */
export function keepOneTheme(): void {
  const settings = useSettings.getState();
  if (settings.theme === 'system') chooseFixed(themeFor(settings, systemKind()));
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
