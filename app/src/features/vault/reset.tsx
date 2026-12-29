import { useState } from 'react';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { fold } from '@/search/match';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { TextField } from '@/ui/TextField';
import { toast } from '@/ui/toast';
import { attempt } from '../parts/items';
import styles from './dialogs.module.css';

/** Missing accents or capitals still count, as long as it is the right phrase. */
export const isSame = (typed: string, phrase: string): boolean =>
  fold(typed.trim()) === fold(phrase);

/** `true` when the vault was reset. */
export async function resetVault(): Promise<boolean> {
  const agreed = await openDialog<boolean>((close) => <Reset close={close} />);
  if (!agreed) return false;
  const done = await attempt(t("Couldn't reset the vault"), async () => {
    await call('vault.reset');
    return true;
  });
  if (!done) return false;
  toast(t('Vault reset'), {
    kind: 'ok',
    description: t('All values were deleted. Item names are still there for you to fill in again.'),
  });
  return true;
}

function Reset({ close }: { close: (agreed?: boolean) => void }) {
  const [typed, setTyped] = useState('');
  const phrase = t('reset vault');
  return (
    <Dialog
      danger
      title={t('Reset the vault?')}
      submitLabel={t('Delete all values')}
      submitDisabled={!isSame(typed, phrase)}
      onClose={() => close(false)}
      onSubmit={() => close(true)}
    >
      <div className={styles.words}>
        <p>
          {t(
            "Every value in the vault is deleted permanently and can't be recovered. The password and recovery code are removed too.",
          )}
        </p>
        <p>{t('Names, notes and host lists are kept so you can fill the values in again.')}</p>
      </div>
      <TextField
        label={t('Type “{phrase}” to confirm', { phrase })}
        value={typed}
        onChange={setTyped}
      />
    </Dialog>
  );
}
