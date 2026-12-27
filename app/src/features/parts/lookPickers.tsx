import { Monitor, Moon, Sun } from 'lucide-react';
import { t } from '@/i18n';
import { changeSettings, useSettings } from '@/state/settings';
import { themeFor } from '@/styles/themes';
import { Segmented } from '@/ui/Toggle';
import { chooseKind, followSystem } from './themes';

/** Chỉ hỏi sáng hay tối. Từng theme thì chọn ở trang cài đặt. */
export function ThemePicker() {
  const theme = useSettings((settings) =>
    // Sáng hay tối của máy không đổi được câu trả lời khi app đang luôn dùng một theme.
    settings.theme === 'system' ? 'system' : themeFor(settings, 'light').kind,
  );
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
      onChange={(kind) => (kind === 'system' ? followSystem() : chooseKind(kind))}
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
