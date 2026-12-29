import { Monitor, Moon, Sun } from 'lucide-react';
import { t } from '@/i18n';
import { changeSettings, useSettings } from '@/state/settings';
import { themeFor } from '@/styles/themes';
import { Segmented } from '@/ui/Toggle';
import { chooseKind, followSystem } from './themes';

/** Only asks light or dark. Individual themes are chosen on the settings page. */
export function ThemePicker() {
  const theme = useSettings((settings) =>
    // The machine's light or dark does not change the answer while the app always uses one theme.
    settings.theme === 'system' ? 'system' : themeFor(settings, 'light').kind,
  );
  return (
    <Segmented
      size="md"
      label={t('Theme')}
      value={theme}
      options={[
        { value: 'system', label: t('System'), icon: Monitor },
        { value: 'light', label: t('Light'), icon: Sun },
        { value: 'dark', label: t('Dark'), icon: Moon },
      ]}
      onChange={(kind) => (kind === 'system' ? followSystem() : chooseKind(kind))}
    />
  );
}

export function LanguagePicker() {
  const language = useSettings((settings) => settings.language);
  return (
    <Segmented
      size="md"
      label={t('Language')}
      value={language}
      options={[
        { value: 'system', label: t('System'), icon: Monitor },
        { value: 'vi', label: 'Tiếng Việt' },
        { value: 'en', label: 'English' },
      ]}
      onChange={(language) => changeSettings({ language })}
    />
  );
}
