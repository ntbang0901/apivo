import { useEffect, useState } from 'react';
import type { VaultGrantView } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { formatAgo } from '@/i18n/ago';
import { onEngine } from '@/state/events';
import { useSettings } from '@/state/settings';
import { openSettings } from '@/state/settingsPage';
import { Button } from '@/ui/Button';
import { Banner, EmptyState } from '@/ui/Notice';
import { toast } from '@/ui/toast';
import { attempt } from '../parts/items';
import { Waiting } from '../parts/Waiting';
import styles from './VaultTab.module.css';

function useGrants() {
  const [grants, setGrants] = useState<VaultGrantView[] | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  useEffect(() => {
    let isGone = false;
    const read = () =>
      void call('vault.grants').then(
        (grants) => {
          if (isGone) return;
          setGrants(grants);
          setProblem(null);
        },
        (error) => !isGone && setProblem(errorMessage(error)),
      );
    read();
    const stops = [onEngine('vaultChanged', read), onEngine('resync', read)];
    return () => {
      isGone = true;
      for (const stop of stops) stop();
    };
  }, []);
  return { grants, problem };
}

/** Những collection mà script được dùng két không cần hỏi. */
export function GrantList() {
  const { grants, problem } = useGrants();
  const isNever = useSettings((settings) => settings.vault.scripts === 'never');
  if (problem) return <EmptyState title={t('Chưa đọc được các quyền')}>{problem}</EmptyState>;
  if (!grants) return <Waiting />;
  return (
    <div className={styles.grants}>
      {isNever && (
        <Banner
          kind="warn"
          actions={
            <Button size="sm" onClick={() => openSettings('vault')}>
              {t('Mở cài đặt')}
            </Button>
          }
        >
          {t('Đang chặn mọi script dùng két, kể cả những collection dưới đây.')}
        </Banner>
      )}
      <p className={styles.about}>
        {t(
          'Script gọi pm.vault thì app hỏi bạn trước. Collection nào được luôn cho phép thì nằm ở đây. Script bị sửa ở ngoài app thì phải hỏi lại.',
        )}
      </p>
      {grants.length === 0 ? (
        <p className={styles.note}>{t('Chưa collection nào được luôn cho phép.')}</p>
      ) : (
        <ul className={styles.list} aria-label={t('Quyền của script')}>
          {grants.map((grant) => (
            <Grant key={`${grant.workspace} ${grant.owner}`} grant={grant} />
          ))}
        </ul>
      )}
    </div>
  );
}

function Grant({ grant }: { grant: VaultGrantView }) {
  const { workspace, workspaceName, owner, name, at } = grant;
  const revoke = async () => {
    const done = await attempt(t('Chưa thu hồi được'), async () => {
      await call('vault.revoke', { workspace, owner });
      return true;
    });
    if (done) {
      toast(t('Đã thu hồi quyền của “{name}”', { name }), {
        kind: 'ok',
        description: t('Lần tới script của nó gọi két thì app hỏi lại.'),
      });
    }
  };
  const where = workspaceName ?? t('Workspace không còn trong app');
  return (
    <li className={styles.grant}>
      <div className={styles.words}>
        <div className={styles.name} title={name}>
          {name}
        </div>
        <div className={styles.note}>
          {t('{workspace}, cho phép {when}', { workspace: where, when: formatAgo(at) })}
        </div>
      </div>
      <Button
        size="sm"
        onClick={() => void revoke()}
        aria-label={t('Thu hồi quyền của {name}', { name })}
      >
        {t('Thu hồi')}
      </Button>
    </li>
  );
}
