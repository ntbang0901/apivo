import { Copy, Download, RefreshCw, SquareTerminal, Trash2 } from 'lucide-react';
import { useEffect } from 'react';
import { COMMAND } from '@/brand/name';
import type { CommandLineInfo } from '@/engine/api';
import { typeInTerminal } from '@/features/parts/typeInTerminal';
import { t } from '@/i18n';
import { Button, IconButton } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { Banner } from '@/ui/Notice';
import { check, install, remove, useCommandLine } from '../commandLine';
import { Block, Group, Line } from '../Line';
import styles from './pages.module.css';

const EXAMPLES: { command: string; what: () => string }[] = [
  {
    command: `${COMMAND} open .`,
    what: () => t('Opens the current folder in the app. “{cli} .” is a shorter way.'),
  },
  {
    command: `${COMMAND} send https://example.com`,
    what: () => t('Sends a request and prints the response.'),
  },
  {
    command: `${COMMAND} run collection.json`,
    what: () =>
      t('Runs a Postman collection file. It fails when a test fails, so you can use it in CI.'),
  },
  { command: `${COMMAND} --help`, what: () => t('Shows every command and option.') },
];

export function CommandLinePage() {
  const info = useCommandLine((state) => state.info);
  useEffect(() => {
    if (useCommandLine.getState().info === undefined) void check();
  }, []);
  return (
    <>
      <p>{t('Send requests, run collections and open workspaces right from the terminal.')}</p>
      <Group>
        <Line title={t('The {cli} command for your terminal')} hint={describe(info)}>
          <Actions info={info} />
        </Line>
        {info?.fix && info.state !== 'absent' && <Fix command={info.fix} />}
      </Group>
      <Group title={t('A few commands to start with')}>
        {EXAMPLES.map(({ command, what }) => (
          <Line key={command} title={command} hint={what()} mono>
            <IconButton
              label={t('Type in the terminal: {command}', { command })}
              icon={SquareTerminal}
              onClick={() => typeInTerminal(command)}
            />
            <IconButton
              label={t('Copy: {command}', { command })}
              icon={Copy}
              onClick={() => void copyText(command)}
            />
          </Line>
        ))}
      </Group>
    </>
  );
}

function describe(info: CommandLineInfo | null | undefined): string {
  if (info === undefined) return t('Asking your terminal…');
  if (info === null) {
    return t("This version doesn't come with an {cli} command to install.");
  }
  const { state, path, target } = info;
  switch (state) {
    case 'absent':
      return t(
        'Will be placed at {path}, no password needed. The terminal inside the app already has it.',
        { path },
      );
    case 'ready':
      return t('Installed at {path}. It updates together with the app.', { path });
    case 'stale':
      return t('The command at {path} points to another copy of the app: {target}', {
        path,
        target: target ?? '',
      });
    case 'foreign':
      return t(
        "There is already a command with this name at {path}. The app didn't put it there, so it leaves it alone.",
        {
          path,
        },
      );
  }
}

function Actions({ info }: { info: CommandLineInfo | null | undefined }) {
  const isBusy = useCommandLine((state) => state.isBusy);
  if (info === null) return null;
  const again = (
    <Button icon={RefreshCw} busy={isBusy} onClick={() => void check()}>
      {t('Check again')}
    </Button>
  );
  switch (info?.state) {
    case 'absent':
      return (
        <Button variant="primary" icon={Download} busy={isBusy} onClick={() => void install()}>
          {t('Install')}
        </Button>
      );
    case 'stale':
      return (
        <>
          <Button variant="primary" icon={Download} busy={isBusy} onClick={() => void install()}>
            {t('Update')}
          </Button>
          <Button icon={Trash2} disabled={isBusy} onClick={() => void remove()}>
            {t('Remove')}
          </Button>
        </>
      );
    case 'ready':
      return (
        <Button icon={Trash2} busy={isBusy} onClick={() => void remove()}>
          {t('Remove')}
        </Button>
      );
    default:
      return again;
  }
}

/** The command is in place but the user's shell does not search that folder. */
function Fix({ command }: { command: string }) {
  const isBusy = useCommandLine((state) => state.isBusy);
  return (
    <Block title={t('The {cli} command for your terminal')}>
      <Banner kind="warn">
        <div className={styles.fix}>
          {t(
            "Your terminal doesn't look for commands in this folder yet. Run the command below once, then open a new terminal.",
          )}
          <span className={styles.command}>
            <code className="mono selectable">{command}</code>
            <IconButton
              label={t('Copy this command')}
              icon={Copy}
              size="sm"
              onClick={() => void copyText(command)}
            />
          </span>
          <span className={styles.steps}>
            <Button size="sm" icon={SquareTerminal} onClick={() => typeInTerminal(command)}>
              {t('Type it in the terminal')}
            </Button>
            <Button size="sm" icon={RefreshCw} busy={isBusy} onClick={() => void check()}>
              {t('Check again')}
            </Button>
          </span>
        </div>
      </Banner>
    </Block>
  );
}
