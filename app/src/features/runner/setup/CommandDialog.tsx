import { Copy } from 'lucide-react';
import { useState } from 'react';
import { VAULT_PASSWORD_VARIABLE } from '@/brand/name';
import type { RunCommandGap } from '@/engine/api';
import { call } from '@/engine/client';
import { useLoaded } from '@/features/parts/useLoaded';
import { Waiting } from '@/features/parts/Waiting';
import { sentence, t } from '@/i18n';
import { Button } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Banner } from '@/ui/Notice';
import { Checkbox } from '@/ui/Toggle';
import { environmentOf } from '../start';
import type { RunState } from '../tab';
import styles from './CommandDialog.module.css';

export function openCommand(state: RunState): void {
  void openDialog((close) => <CommandDialog state={state} onClose={() => close()} />);
}

/**
 * The command running exactly what is selected from the command line, and what it does differently from the
 * app.
 */
function CommandDialog({ state, onClose }: { state: RunState; onClose: () => void }) {
  const { targets, config } = state;
  const [junit, setJunit] = useState(false);
  const environment = environmentOf(config);
  const { value, problem } = useLoaded(String(junit), () =>
    call('run.command', { targets, config, junit, ...(environment ? { environment } : {}) }),
  );
  return (
    <Dialog
      title={t('Command for CI')}
      description={t(
        'Runs these same requests from the command line, straight from the workspace files.',
      )}
      size="md"
      onClose={onClose}
      extra={
        <Checkbox label={t('Also write a JUnit report')} checked={junit} onChange={setJunit} />
      }
    >
      {!value && !problem && <Waiting />}
      {problem && <Banner kind="error">{sentence(problem)}</Banner>}
      {value && (
        <>
          <div className={styles.box}>
            <pre className="selectable">{value.command}</pre>
            <Button
              variant="primary"
              size="sm"
              icon={Copy}
              data-first-focus
              onClick={() => void copyText(value.command)}
            >
              {t('Copy')}
            </Button>
          </div>
          <p className={styles.folder}>
            {t('Run it in the workspace folder: {folder}', { folder: value.folder })}
          </p>
          {value.gaps.length > 0 && (
            <ul className={styles.gaps}>
              {value.gaps.map((gap) => (
                <li key={gap.kind}>{gapText(gap)}</li>
              ))}
            </ul>
          )}
        </>
      )}
    </Dialog>
  );
}

function vaultText({ names, unlisted }: Extract<RunCommandGap, { kind: 'vault' }>): string {
  const listed = names.length
    ? t(
        'The machine needs a vault with these items: {names}. Add them with {cli} secret create and unlock with the {variable} environment variable. To run without a vault, use secret variables instead.',
        { names: names.join(', '), variable: VAULT_PASSWORD_VARIABLE },
      )
    : t('The machine needs its own vault, unlocked with the {variable} environment variable.', {
        variable: VAULT_PASSWORD_VARIABLE,
      });
  if (!unlisted) return listed;
  return `${listed} ${t('Scripts also use items whose names are only put together while running, so they are not listed here.')}`;
}

function gapText(gap: RunCommandGap): string {
  switch (gap.kind) {
    case 'secrets':
      return t(
        'Set these environment variables on the machine first: {names}. Secret values are not in the files.',
        {
          names: gap.variables.join(', '),
        },
      );
    case 'localValues':
      return t(
        "The command uses the values in the files. It can't see this machine's own values of: {names}.",
        {
          names: gap.variables.join(', '),
        },
      );
    case 'questions':
      return t(
        'Set the answers in environment variables on the machine first: {names}. The answers are not part of the command.',
        {
          names: gap.variables.map((variable, at) => `${variable} (${gap.names[at]})`).join(', '),
        },
      );
    case 'presets':
      return t(
        'Questions with a preset use that preset on the other machine, even if you typed something else here: {names}. Add --answer to the command to change one.',
        { names: gap.names.join(', ') },
      );
    case 'vault':
      return vaultText(gap);
    case 'vaultScripts':
      return t(
        '--allow-vault-scripts lets every script in the run read the vault. Keep it only if you trust those scripts.',
      );
    case 'aws':
      return t('The machine needs these AWS profiles in ~/.aws: {names}.', {
        names: gap.profiles.join(', '),
      });
    case 'logins':
      return t(
        'These requests need someone to sign in with a browser, so the machine cannot get a token by itself: {names}. Switch to Client Credentials or From a login request.',
        { names: gap.requests.join(', ') },
      );
    case 'together':
      return t(
        'Requests run side by side within an iteration only when the run configuration is saved under a name.',
      );
    case 'split':
      return t(
        "There is one command per collection, so variables don't carry over from one to the next.",
      );
    case 'cookies':
      return t("Cookies in the app don't come along. The command starts with an empty cookie jar.");
    case 'proxy':
      return t("The app's proxy doesn't come along. Add --proxy if the machine needs one.");
    case 'certificates':
      return t("The app's client certificates don't come along. Add --ssl-client-cert if needed.");
    case 'dataOutside':
      return t("The data file is outside the workspace, so other machines won't have it.");
  }
}
