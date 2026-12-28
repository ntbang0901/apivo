import { Columns2, Proportions, RotateCcw, Rows2 } from 'lucide-react';
import type { RequestLayout, VariableColumns } from '@/engine/api';
import { LanguagePicker } from '@/features/parts/lookPickers';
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
      <Group title={t('Appearance')}>
        <Line of="language">
          <LanguagePicker />
        </Line>
        <Line of="zoom">
          <Select
            label={t('Interface size')}
            value={zoom}
            options={zooms.map((value) => ({ value, label: `${value}%` }))}
            onChange={(value) => changeSettings({ zoom: value })}
          />
        </Line>
        <Line of="requestLayout">
          <Segmented<RequestLayout>
            size="md"
            label={t('Response position')}
            value={settings.requestLayout}
            options={[
              { value: 'rows', label: t('Below'), icon: Rows2 },
              { value: 'columns', label: t('Right'), icon: Columns2 },
              { value: 'auto', label: t('Automatic§width'), icon: Proportions },
            ]}
            onChange={(requestLayout) => changeSettings({ requestLayout })}
          />
        </Line>
        <Line
          title={t('Reset layout')}
          hint={t(
            'Bars, panels and their sizes go back to how they were at first. No tabs are closed.',
          )}
        >
          <Button icon={RotateCcw} onClick={() => runCommand('view.reset')}>
            {t('Reset')}
          </Button>
        </Line>
        <Line of="variableColumns">
          <Segmented<VariableColumns>
            size="md"
            label={t('Variable table')}
            value={settings.variableColumns}
            options={[
              { value: 'one', label: t('One value column') },
              { value: 'two', label: t('Initial and Current') },
            ]}
            onChange={(variableColumns) => changeSettings({ variableColumns })}
          />
        </Line>
      </Group>
      <Group title={t('Tabs and saving')}>
        <FlagLine
          of="previewTabs"
          hint={t(
            'A preview tab is replaced when you open something else. Edit it or double-click to keep it.',
          )}
        />
        <FlagLine of="tabIcons" />
        <FlagLine of="wrapTabs" hint={t('When off, the tab row scrolls sideways.')} />
        <FlagLine
          of="confirmClose"
          hint={t('When off, your changes are kept as a draft. Reopen the tab to continue.')}
        />
        <FlagLine
          of="autoSave"
          hint={t(
            'Writes to the file one second after you stop typing. A request without a place still waits for you to choose one.',
          )}
        />
      </Group>
    </>
  );
}
