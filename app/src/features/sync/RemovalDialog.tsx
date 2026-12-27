import { useState } from 'react';
import type { Removal } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { kindName } from '@/features/parts/kindName';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { namedOr } from '@/ui/ItemName';
import { Banner } from '@/ui/Notice';
import { useSync } from './state';
import styles from './sync.module.css';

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
      title={t('{count} mục đã biến mất khỏi máy này', { count })}
      description={t(
        'App không xóa chúng. Có thể do đổi nhánh Git, rút ổ đĩa hay xóa nhầm thư mục. Server chưa bị đụng tới.',
      )}
      size="md"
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
            {t('Lấy lại {count} mục', { count })}
          </Button>
          <Button
            variant="danger"
            busy={busy === true}
            disabled={busy !== null || count === 0}
            onClick={() => void answer(true)}
          >
            {t('Xóa cả trên server')}
          </Button>
        </>
      }
    >
      {failure && <Banner kind="error">{failure}</Banner>}
      <ul className={styles.names}>
        {removals.map(({ id, name, kind }) => (
          <li key={id}>
            <span>{namedOr(name)}</span>
            <span className={styles.dim}>{kindName(kind)}</span>
          </li>
        ))}
      </ul>
    </Dialog>
  );
}
