import { Columns2, Monitor, Moon, Proportions, RotateCcw, Rows2, Sun } from 'lucide-react';
import type { Language, RequestLayout, ThemeChoice, VariableColumns } from '@/engine/api';
import { t } from '@/i18n';
import { runCommand } from '@/shell/registry';
import { changeSettings, useSettings } from '@/state/settings';
import { Button } from '@/ui/Button';
import { Select } from '@/ui/Select';
import { Segmented } from '@/ui/Toggle';
import { FlagLine, Group, Line } from '../Line';

const ZOOMS = [60, 70, 80, 90, 100, 110, 120, 130, 140, 150, 175, 200];

export function GeneralPage() {
  const settings = useSettings();
  const { zoom } = settings;
  const zooms = ZOOMS.includes(zoom) ? ZOOMS : [...ZOOMS, zoom].toSorted((a, b) => a - b);
  return (
    <>
      <Group title={t('Giao diện')}>
        <Line of="theme">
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
        <Line of="language">
          <Segmented<Language>
            size="md"
            label={t('Ngôn ngữ')}
            value={settings.language}
            options={[
              { value: 'system', label: t('Theo hệ thống'), icon: Monitor },
              { value: 'vi', label: 'Tiếng Việt' },
              { value: 'en', label: 'English' },
            ]}
            onChange={(language) => changeSettings({ language })}
          />
        </Line>
        <Line of="zoom">
          <Select
            label={t('Cỡ giao diện')}
            value={zoom}
            options={zooms.map((value) => ({ value, label: `${value}%` }))}
            onChange={(value) => changeSettings({ zoom: value })}
          />
        </Line>
        <Line of="requestLayout">
          <Segmented<RequestLayout>
            size="md"
            label={t('Chỗ hiện response')}
            value={settings.requestLayout}
            options={[
              { value: 'rows', label: t('Bên dưới'), icon: Rows2 },
              { value: 'columns', label: t('Bên phải'), icon: Columns2 },
              { value: 'auto', label: t('Tùy bề ngang'), icon: Proportions },
            ]}
            onChange={(requestLayout) => changeSettings({ requestLayout })}
          />
        </Line>
        <Line
          title={t('Đặt lại bố cục')}
          hint={t('Các thanh, các khung và cỡ của chúng về như lúc mới cài. Không đóng tab nào.')}
        >
          <Button icon={RotateCcw} onClick={() => runCommand('view.reset')}>
            {t('Đặt lại')}
          </Button>
        </Line>
        <Line of="variableColumns">
          <Segmented<VariableColumns>
            size="md"
            label={t('Bảng biến')}
            value={settings.variableColumns}
            options={[
              { value: 'one', label: t('Một cột giá trị') },
              { value: 'two', label: t('Initial và Current') },
            ]}
            onChange={(variableColumns) => changeSettings({ variableColumns })}
          />
        </Line>
      </Group>
      <Group title={t('Tab và lưu')}>
        <FlagLine
          of="previewTabs"
          hint={t('Tab mở tạm bị thay khi mở phần tử khác. Sửa hoặc bấm đúp thì tab được giữ lại.')}
        />
        <FlagLine of="tabIcons" />
        <FlagLine of="wrapTabs" hint={t('Tắt thì hàng tab cuộn ngang.')} />
        <FlagLine
          of="confirmClose"
          hint={t('Tắt thì thay đổi được giữ làm bản nháp, mở lại tab là thấy tiếp.')}
        />
        <FlagLine
          of="autoSave"
          hint={t(
            'Ghi vào file sau khi ngừng gõ một giây. Request chưa có chỗ lưu thì vẫn đợi bạn chọn.',
          )}
        />
      </Group>
    </>
  );
}
