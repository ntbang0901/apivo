import { Monitor, Moon, Sun } from 'lucide-react';
import { t } from '@/i18n';
import { changeSettings, useSettings } from '@/state/settings';
import { Segmented } from '@/ui/Toggle';

export function ThemePicker() {
  const theme = useSettings((settings) => settings.theme);
  return (
    <Segmented
      size="md"
      label={t('Nền')}
      value={theme}
      options={[
        { value: 'system', label: t('Theo hệ thống'), icon: Monitor },
        { value: 'light', label: t('Sáng'), icon: Sun },
        { value: 'dark', label: t('Tối'), icon: Moon },
      ]}
      onChange={(theme) => changeSettings({ theme })}
    />
  );
}

export function LanguagePicker() {
  const language = useSettings((settings) => settings.language);
  return (
    <Segmented
      size="md"
      label={t('Ngôn ngữ')}
      value={language}
      options={[
        { value: 'system', label: t('Theo hệ thống'), icon: Monitor },
        { value: 'vi', label: 'Tiếng Việt' },
        { value: 'en', label: 'English' },
      ]}
      onChange={(language) => changeSettings({ language })}
    />
  );
}
