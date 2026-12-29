import { Copy, Download, RefreshCw, SquareTerminal, Trash2 } from 'lucide-react';
import type { CommandLineInfo } from '@/engine/api';
import { typeInTerminal } from '@/features/parts/typeInTerminal';
import { t } from '@/i18n';
import { Button, IconButton } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { Banner } from '@/ui/Notice';
import { check, install, remove, useCommandLine } from '../commandLine';
import { Block } from '../Line';
import styles from './pages.module.css';

export function describe(info: CommandLineInfo | null | undefined): string {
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

export function CommandActions({ info }: { info: CommandLineInfo | null | undefined }) {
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
export function CommandFix({ command }: { command: string }) {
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
