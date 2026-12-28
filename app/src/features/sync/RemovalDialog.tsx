import { useState } from 'react';
import type { Removal } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { namedOr } from '@/ui/ItemName';
import { Banner } from '@/ui/Notice';
import { useSync } from './state';
import styles from './sync.module.css';
import { partKind } from './words';

export async function openRemovals(): Promise<void> {
  await openDialog((close) => <Removals close={close} />);
}

function Removals({ close }: { close: () => void }) {
  const removals: Removal[] = useSync(({ state }) => state?.removals ?? []);
  const [busy, setBusy] = useState<boolean | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const answer = async (allow: boolean) => {
    setBusy(allow);
    try {
      useSync.setState({ state: await call('sync.allowRemoval', { allow }) });
      close();
    } catch (error) {
      setFailure(errorMessage(error));
      setBusy(null);
    }
  };
  const count = removals.length;
  return (
    <Dialog
      title={t('{count} {count:item is|items are} missing from this machine', { count })}
      description={t(
        "They weren't deleted in the app. This can happen after switching Git branches, disconnecting a drive or deleting a folder. Nothing on the server has changed.",
      )}
      size="md"
      waiting={busy !== null}
      onClose={close}
      extra={
        <>
          <Button
            variant="primary"
            data-first-focus
            busy={busy === false}
            disabled={busy !== null || count === 0}
            onClick={() => void answer(false)}
          >
            {t('Restore {count} {count:item|items}', { count })}
          </Button>
          <Button
            variant="danger"
            busy={busy === true}
            disabled={busy !== null || count === 0}
            onClick={() => void answer(true)}
          >
            {t('Delete from server')}
          </Button>
        </>
      }
    >
      <ul className={styles.names}>
        {removals.map(({ id, name, kind }) => (
          <li key={id}>
            <span>{namedOr(name)}</span>
            <span className={styles.dim}>{partKind(kind)}</span>
          </li>
        ))}
      </ul>
      {failure && <Banner kind="error">{failure}</Banner>}
    </Dialog>
  );
}
