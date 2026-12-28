import { chooseFixed, slotOf } from '@/features/parts/themes';
import { t } from '@/i18n';
import { changeSettings, useSettings } from '@/state/settings';
import { systemKind } from '@/state/theme';
import { type Theme, themeFor, themeName } from '@/styles/themes';
import { toast } from '@/ui/toast';

export const chooseSlot = (theme: Theme): void =>
  changeSettings({ [slotOf(theme.kind)]: theme.id });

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
  toast(t('Using {name} day and night', { name: themeName(theme) }), {
    description: t('This theme does not match your system, so the app stopped following it.'),
    action: { label: t('Match system again'), run: () => changeSettings({ theme: 'system' }) },
  });
}

/** Giữ nguyên theme đang thấy, từ giờ máy đổi sáng tối cũng không đổi. */
export function keepOneTheme(): void {
  const settings = useSettings.getState();
  if (settings.theme === 'system') chooseFixed(themeFor(settings, systemKind()));
}
