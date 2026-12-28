import { useState } from 'react';
import type { OnTaken, VaultImport } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { sentence, t } from '@/i18n';
import { platform } from '@/platform';
import { withVault } from '@/state/vault';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Badge } from '@/ui/Labels';
import { Banner } from '@/ui/Notice';
import { TextField } from '@/ui/TextField';
import { Segmented } from '@/ui/Toggle';
import { toast } from '@/ui/toast';
import { attempt } from '../parts/items';
import styles from './dialogs.module.css';

export async function importVault(): Promise<void> {
  await attempt(t("Couldn't read the vault file"), async () => {
    const [path] = await platform.pickFiles({
      title: t('Choose a vault file exported from {app} or Postman'),
      types: [{ name: 'JSON', extensions: ['json'] }],
    });
    if (!path) return;
    const found = await call('vault.readImport', { path });
    await openDialog<void>((close) => <ImportDialog path={path} first={found} close={close} />);
  });
}

interface Props {
  path: string;
  first: VaultImport;
  close: () => void;
}

function ImportDialog({ path, first, close }: Props) {
  const [found, setFound] = useState(first);
  const [password, setPassword] = useState('');
  const [onTaken, setOnTaken] = useState<OnTaken>('keep');
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const { needsPassword, items, skipped } = found;
  const taken = items.filter((item) => item.taken).length;
  const from = { path, ...(password ? { password } : {}) };

  const submit = async () => {
    setBusy(true);
    setProblem(null);
    try {
      if (needsPassword) {
        setFound(await call('vault.readImport', from));
        return;
      }
      const done = await withVault(() => call('vault.import', { ...from, onTaken }));
      if (!done) return;
      close();
      const { added, replaced, kept } = done;
      toast(t('Imported {count} {count:item|items} into the vault', { count: added + replaced }), {
        kind: 'ok',
        description:
          [
            replaced > 0 &&
              t('{count} {count:item|items} with the same name {count:was|were} replaced.', {
                count: replaced,
              }),
            kept > 0 &&
              t('{count} {count:item|items} with the same name {count:was|were} kept as before.', {
                count: kept,
              }),
          ]
            .filter(Boolean)
            .join(' ') || undefined,
      });
    } catch (error) {
      setProblem(errorMessage(error));
    } finally {
      setBusy(false);
    }
  };

  if (needsPassword) {
    return (
      <Dialog
        key="password"
        title={t('Open the vault file')}
        description={t('This file is encrypted. Type the password set when it was exported.')}
        submitLabel={t('Open file')}
        submitDisabled={!password}
        busy={busy}
        onClose={close}
        onSubmit={() => void submit()}
      >
        <TextField
          label={t('File password')}
          type="password"
          value={password}
          onChange={(text) => {
            setPassword(text);
            setProblem(null);
          }}
          error={problem}
        />
      </Dialog>
    );
  }
  return (
    <Dialog
      key="preview"
      size="md"
      title={t('Import into the vault')}
      submitLabel={t('Import {count} {count:item|items}', {
        count: onTaken === 'keep' ? items.length - taken : items.length,
      })}
      submitDisabled={!items.length || (onTaken === 'keep' && taken === items.length)}
      busy={busy}
      onClose={close}
      onSubmit={() => void submit()}
    >
      {problem && <Banner kind="error">{problem}</Banner>}
      {items.length === 0 && (
        <p className={styles.words}>{t('There is nothing to import in this file.')}</p>
      )}
      {items.length > 0 && (
        <section className={styles.preview} aria-label={t('Items in the file')}>
          <ul>
            {items.map(({ name, hasValue, domains, taken }) => (
              <li key={name}>
                <span className={styles.name} title={name}>
                  {name}
                </span>
                {domains.length > 0 && <span className={styles.aside}>{domains.join(', ')}</span>}
                {!hasValue && <Badge>{t('No value yet')}</Badge>}
                {taken && <Badge tone="warn">{t('Same name')}</Badge>}
              </li>
            ))}
          </ul>
        </section>
      )}
      {taken > 0 && (
        <div className={styles.row}>
          <span>
            {t('{count} {count:item is|items are} already in the vault:', { count: taken })}
          </span>
          <Segmented
            label={t('Items with the same name')}
            value={onTaken}
            options={[
              { value: 'keep', label: t('Keep the vault version') },
              { value: 'replace', label: t("Use the file's version") },
            ]}
            onChange={setOnTaken}
          />
        </div>
      )}
      {skipped.length > 0 && (
        <Banner kind="warn">
          {t("{count} {count:entry|entries} can't be imported:", { count: skipped.length })}
          {skipped.map(({ name, reason }, index) => (
            <div key={index}>{name ? `${name}: ${sentence(reason)}` : sentence(reason)}</div>
          ))}
        </Banner>
      )}
    </Dialog>
  );
}
