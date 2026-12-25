import { Columns2, Monitor, Moon, Rows2, Sun } from 'lucide-react';
import type { Language, RequestLayout, ThemeChoice } from '@/engine/api';
import { t } from '@/i18n';
import { changeSettings, useSettings } from '@/state/settings';
import { Select } from '@/ui/Select';
import { Segmented, Switch } from '@/ui/Toggle';
import { Group, Line, SwitchLine } from '../Line';

const ZOOMS = [60, 70, 80, 90, 100, 110, 120, 130, 140, 150, 175, 200];

export function GeneralPage() {
  const settings = useSettings();
  const { zoom } = settings;
  const zooms = ZOOMS.includes(zoom) ? ZOOMS : [...ZOOMS, zoom].toSorted((a, b) => a - b);
  return (
    <>
      <Group title={t('Giao diện')}>
        <Line title={t('Nền')}>
          <Segmented<ThemeChoice>
            size="md"
            label={t('Nền')}
            value={settings.theme}
            options={[
              { value: 'system', label: t('Theo hệ thống'), icon: Monitor },
              { value: 'light', label: t('Sáng'), icon: Sun },
              { value: 'dark', label: t('Tối'), icon: Moon },
            ]}
            onChange={(theme) => changeSettings({ theme })}
          />
        </Line>
        <Line title={t('Ngôn ngữ')}>
          <Segmented<Language>
            size="md"
            label={t('Ngôn ngữ')}
            value={settings.language}
            options={[
              { value: 'vi', label: 'Tiếng Việt' },
              { value: 'en', label: 'English' },
            ]}
            onChange={(language) => changeSettings({ language })}
          />
        </Line>
        <Line title={t('Cỡ giao diện')}>
          <Select
            label={t('Cỡ giao diện')}
            value={zoom}
            options={zooms.map((value) => ({ value, label: `${value}%` }))}
            onChange={(value) => changeSettings({ zoom: value })}
          />
        </Line>
        <Line title={t('Chỗ hiện response')}>
          <Segmented<RequestLayout>
            size="md"
            label={t('Chỗ hiện response')}
            value={settings.requestLayout}
            options={[
              { value: 'rows', label: t('Bên dưới'), icon: Rows2 },
              { value: 'columns', label: t('Bên phải'), icon: Columns2 },
            ]}
            onChange={(requestLayout) => changeSettings({ requestLayout })}
          />
        </Line>
      </Group>
      <Group title={t('Tab và lưu')}>
        <SwitchLine>
          <Switch
            label={t('Bấm một lần chỉ mở tạm')}
            hint={t(
              'Tab mở tạm bị thay khi mở phần tử khác. Sửa hoặc bấm đúp thì tab được giữ lại.',
            )}
            checked={settings.previewTabs}
            onChange={(previewTabs) => changeSettings({ previewTabs })}
          />
        </SwitchLine>
        <SwitchLine>
          <Switch
            label={t('Hỏi trước khi đóng tab còn thay đổi chưa lưu')}
            checked={settings.confirmClose}
            onChange={(confirmClose) => changeSettings({ confirmClose })}
          />
        </SwitchLine>
        <SwitchLine>
          <Switch
            label={t('Tự lưu')}
            hint={t(
              'Ghi vào file sau khi ngừng gõ một giây. Request chưa có chỗ lưu thì vẫn đợi bạn chọn.',
            )}
            checked={settings.autoSave}
            onChange={(autoSave) => changeSettings({ autoSave })}
          />
        </SwitchLine>
      </Group>
    </>
  );
}
