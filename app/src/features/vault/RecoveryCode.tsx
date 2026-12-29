import { Copy, Download } from 'lucide-react';
import { useState } from 'react';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { Button } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Checkbox } from '@/ui/Toggle';
import { toast } from '@/ui/toast';
import { attempt } from '../parts/items';
import styles from './dialogs.module.css';

/**
 * The code exists only here; once the dialog closes the app does not know it either. `false` when closed
 * without saying it was saved.
 */
export async function showCode(code: string): Promise<boolean> {
  return (await openDialog<true>((close) => <RecoveryCode code={code} close={close} />)) ?? false;
}

function RecoveryCode({ code, close }: { code: string; close: (kept?: true) => void }) {
  const [kept, setKept] = useState(false);
  const save = () =>
    attempt(t("Couldn't save"), async () => {
      const path = await platform.pickSavePath({
        title: t('Save the recovery code'),
        name: t('vault-recovery-code.txt'),
      });
      if (!path) return;
      await call('vault.saveCode', { path, text: contentOf(code) });
      setKept(true);
      toast(t('Recovery code saved'), { kind: 'ok', description: path });
    });
  return (
    <Dialog
      title={t('Vault recovery code')}
      description={t(
        "If you forget the password, only this code can open the vault. Keep it somewhere other than this machine. The app doesn't store it and won't show it again.",
      )}
      onClose={() => close(kept || undefined)}
      extra={
        // The password already changed, so there is nothing to cancel here.
        <div className={styles.answers}>
          <Button variant="primary" disabled={!kept} onClick={() => close(true)}>
            {t('Done')}
          </Button>
        </div>
      }
    >
      <output className={styles.code} aria-label={t('Recovery code')}>
        {code}
      </output>
      <div className={styles.row}>
        <Button icon={Copy} onClick={() => void copyText(code, t('Recovery code copied'))}>
          {t('Copy code')}
        </Button>
        <Button icon={Download} onClick={() => void save()}>
          {t('Save to a file…')}
        </Button>
      </div>
      <Checkbox label={t("I've stored this code")} checked={kept} onChange={setKept} />
    </Dialog>
  );
}

const contentOf = (code: string) =>
  [
    t('Recovery code for the {app} vault'),
    '',
    code,
    '',
    t(
      'Anyone with this code and your machine can open the vault. Creating a new code makes this one stop working.',
    ),
    '',
  ].join('\n');
