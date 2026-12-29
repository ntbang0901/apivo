import { useState } from 'react';
import type { VaultItemView } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { withVault } from '@/state/vault';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Banner } from '@/ui/Notice';
import { TextField } from '@/ui/TextField';
import { Segmented } from '@/ui/Toggle';
import { toast } from '@/ui/toast';
import { attempt } from '../parts/items';
import styles from './dialogs.module.css';
import { isSame } from './reset';

/** Without `password` values are written as readable text. */
interface Choice {
  password?: string;
}

/** Without `items` it is the whole vault. */
export async function exportVault(items?: VaultItemView[]): Promise<void> {
  const choice = await openDialog<Choice>((close) => (
    <ExportDialog count={items?.length ?? null} close={close} />
  ));
  if (!choice) return;
  await attempt(t("Couldn't export the vault"), async () => {
    const path = await platform.pickSavePath({
      title: t('Export the vault to a file'),
      name: choice.password ? t('vault.json') : t('vault-not-encrypted.json'),
    });
    if (!path) return;
    const how = choice.password ? { password: choice.password } : { plain: true };
    const ids = items ? { ids: items.map(({ id }) => id) } : {};
    const done = await withVault(() => call('vault.export', { path, ...how, ...ids }));
    if (!done) return;
    const advice = choice.password
      ? t("Remember the file's password. Without it, the file can't be opened.")
      : t('This file contains the real values. Delete it when you no longer need it.');
    const skipped = done.linked
      ? t('{count} {count:item|items} from external stores are not in the file.', {
          count: done.linked,
        })
      : '';
    toast(t('Exported {count} {count:item|items}', { count: done.count }), {
      kind: choice.password && !done.linked ? 'ok' : 'warn',
      description: [skipped, advice].filter(Boolean).join(' '),
      action: { label: t('Show file'), run: () => void platform.reveal(path) },
    });
  });
}

function ExportDialog({
  count,
  close,
}: {
  count: number | null;
  close: (choice?: Choice) => void;
}) {
  const [kind, setKind] = useState<'sealed' | 'plain'>('sealed');
  const [password, setPassword] = useState('');
  const [again, setAgain] = useState('');
  const [typed, setTyped] = useState('');
  const phrase = t('not encrypted');
  const isSealed = kind === 'sealed';
  const isReady = isSealed ? password !== '' && password === again : isSame(typed, phrase);
  return (
    <Dialog
      title={
        count === null
          ? t('Export the vault')
          : t('Export {count} vault {count:item|items}', { count })
      }
      submitLabel={t('Choose where to save…')}
      submitDisabled={!isReady}
      danger={!isSealed}
      onClose={() => close()}
      onSubmit={() => close(isSealed ? { password } : {})}
    >
      <div className={styles.row}>
        <Segmented
          label={t('File format')}
          value={kind}
          options={[
            { value: 'sealed', label: t('Encrypt with a password') },
            { value: 'plain', label: t('Not encrypted') },
          ]}
          onChange={setKind}
        />
      </div>
      {isSealed ? (
        <>
          <p className={styles.words}>
            {t('The other machine needs {app} and this password to open the file.')}
          </p>
          <TextField
            key="password"
            label={t('File password')}
            type="password"
            autoComplete="new-password"
            value={password}
            onChange={setPassword}
          />
          <TextField
            label={t('Type the password again')}
            type="password"
            autoComplete="new-password"
            value={again}
            onChange={setAgain}
            error={again && again !== password ? t("The two don't match") : null}
          />
        </>
      ) : (
        <>
          <Banner kind="warn">
            {t(
              'Every value is written to the file as plain text. Anyone with the file can read it, including backup and folder sync apps.',
            )}
          </Banner>
          <TextField
            key="phrase"
            label={t('Type “{phrase}” to confirm', { phrase })}
            value={typed}
            onChange={setTyped}
          />
        </>
      )}
    </Dialog>
  );
}
