import {
  Archive,
  ArrowRightLeft,
  Download,
  FolderOpen,
  PackageOpen,
  RotateCcw,
  Trash2,
  Upload,
} from 'lucide-react';
import { attempt } from '@/features/parts/items';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { runCommand } from '@/shell/registry';
import { useSession } from '@/state/session';
import { changeSettings, useSettings } from '@/state/settings';
import { Button } from '@/ui/Button';
import { NumberField } from '@/ui/TextField';
import { titleOf } from '../catalog';
import { Group, Line } from '../Line';
import { exportSettings, importSettings, resetSettings } from '../transfer';
import { useTypedNumber } from '../useTypedNumber';

export function DataPage() {
  const { app, workspace } = useSession();
  const open = (path: string) =>
    attempt(t("Couldn't open the folder"), () => platform.reveal(path));
  return (
    <>
      <Group title={t('Data from other apps')}>
        <Line
          title={t('Migrate from Postman or another app')}
          hint={t('Also takes the ZIP file Postman sends when you export all your data.')}
        >
          <Button icon={ArrowRightLeft} onClick={() => runCommand('import.migrate')}>
            {t('Move…')}
          </Button>
        </Line>
      </Group>
      {workspace && (
        <Group title={t('Export all data')}>
          <Line
            title={t('Back up the whole workspace')}
            hint={t(
              'An {app} ZIP with every collection, environment and global variable. Secret values, history, cookies and the vault are not in it.',
            )}
          >
            <Button icon={Archive} onClick={() => runCommand('export.backup')}>
              {t('Back up…')}
            </Button>
          </Line>
          <Line
            title={t('Data dump for Postman')}
            hint={t('A ZIP laid out the way Postman exports all data, to take into Postman.')}
          >
            <Button icon={PackageOpen} onClick={() => runCommand('export.dump')}>
              {t('Export…')}
            </Button>
          </Line>
        </Group>
      )}
      <Group title={t('App settings')}>
        <Line
          title={t('Move to another machine')}
          hint={t(
            'The file leaves out proxy and certificate passwords. Type them again on the new machine.',
          )}
        >
          <Button icon={Download} onClick={() => void exportSettings()}>
            {t('Export settings…')}
          </Button>
          <Button icon={Upload} onClick={() => void importSettings()}>
            {t('Import settings…')}
          </Button>
        </Line>
        <Line title={t('Reset every setting to its default')}>
          <Button icon={RotateCcw} onClick={() => void resetSettings()}>
            {t('Reset')}
          </Button>
        </Line>
      </Group>
      <Trash />
      <Datasets />
      <Group title={t('Where your data is')}>
        {workspace && (
          <Line
            title={t('This workspace')}
            hint={<span className="mono selectable">{workspace.path}</span>}
          >
            <Button icon={FolderOpen} onClick={() => void open(workspace.path)}>
              {t('Show')}
            </Button>
          </Line>
        )}
        {app && (
          <Line
            title={t('History, cookies, local values and settings')}
            hint={<span className="mono selectable">{app.dataDir}</span>}
          >
            <Button icon={FolderOpen} onClick={() => void open(app.dataDir)}>
              {t('Show')}
            </Button>
          </Line>
        )}
        {app && (
          <Line
            title={t('Log of app errors')}
            hint={<span className="mono selectable">{app.logFile}</span>}
          >
            <Button icon={FolderOpen} onClick={() => void open(app.logFile)}>
              {t('Show')}
            </Button>
          </Line>
        )}
      </Group>
    </>
  );
}

function Datasets() {
  const saved = useSettings((settings) => settings.datasets.cacheGb);
  const size = useTypedNumber(saved, (cacheGb) => changeSettings({ datasets: { cacheGb } }));
  return (
    <Group title="Dataset">
      <Line
        of="datasets.cacheGb"
        hint={t(
          'Data files are loaded here so queries are fast. When it is full, the least used copies are dropped.',
        )}
      >
        <NumberField
          label={titleOf('datasets.cacheGb')}
          showLabel={false}
          min={1}
          max={200}
          unit="GB"
          placeholder={String(saved)}
          {...size}
        />
      </Line>
    </Group>
  );
}

function Trash() {
  const { workspace } = useSession();
  const saved = useSettings((settings) => settings.trashDays);
  const days = useTypedNumber(saved, (trashDays) => changeSettings({ trashDays }));
  return (
    <Group title={t('Trash')}>
      <Line
        of="trashDays"
        hint={t(
          'Older items are deleted permanently when you open a workspace. 0 keeps them forever.',
        )}
      >
        <NumberField
          label={titleOf('trashDays')}
          showLabel={false}
          max={3650}
          unit={t('days')}
          placeholder={String(saved)}
          {...days}
        />
      </Line>
      {workspace && (
        <Line title={t('See and restore what you deleted')}>
          <Button icon={Trash2} onClick={() => runCommand('trash.open')}>
            {t('Open the trash')}
          </Button>
        </Line>
      )}
    </Group>
  );
}
