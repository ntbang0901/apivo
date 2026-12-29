import { chooseFixed, slotOf } from '@/features/parts/themes';
import { t } from '@/i18n';
import { changeSettings, useSettings } from '@/state/settings';
import { systemKind } from '@/state/theme';
import { type Theme, themeFor, themeName } from '@/styles/themes';
import { toast } from '@/ui/toast';

export const chooseSlot = (theme: Theme): void =>
  changeSettings({ [slotOf(theme.kind)]: theme.id });

/**
 * Uses a theme at once, for the command palette. Following the machine and picking a theme of the current
 * side only changes that side; the other side must stop following, or picking would change nothing visible.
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

/** Keeps the theme shown; from now on the machine switching light or dark changes nothing. */
export function keepOneTheme(): void {
  const settings = useSettings.getState();
  if (settings.theme === 'system') chooseFixed(themeFor(settings, systemKind()));
}
