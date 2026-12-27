import { useEffect, useState } from 'react';
import type { CookieGrantView } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { formatAgo } from '@/i18n/ago';
import { onEngine } from '@/state/events';
import { Button } from '@/ui/Button';
import { toast } from '@/ui/toast';
import { attempt } from '../parts/items';
import styles from './ScriptAccess.module.css';

function useGrants(): CookieGrantView[] {
  const [grants, setGrants] = useState<CookieGrantView[]>([]);
  useEffect(() => {
    let isGone = false;
    const read = () =>
      // Không đọc được kho thì cả trang đã báo lỗi rồi.
      void call('cookies.grants').then(
        (grants) => !isGone && setGrants(grants ?? []),
        () => {},
      );
    read();
    const stops = [onEngine('cookiesChanged', read), onEngine('resync', read)];
    return () => {
      isGone = true;
      for (const stop of stops) stop();
    };
  }, []);
  return grants;
}

/** Những máy mà script được đọc cookie không cần hỏi. Chưa cho phép gì thì không chiếm chỗ. */
export function ScriptAccess() {
  const grants = useGrants();
  if (!grants.length) return null;
  return (
    <details className={styles.access}>
      <summary>
        {t('Script được đọc cookie không cần hỏi ({count})', { count: grants.length })}
      </summary>
      <ul aria-label={t('Quyền đọc cookie của script')}>
        {grants.map((grant) => (
          <Grant key={`${grant.owner} ${grant.host}`} grant={grant} />
        ))}
      </ul>
    </details>
  );
}

function Grant({ grant: { owner, name, host, at } }: { grant: CookieGrantView }) {
  const revoke = async () => {
    const done = await attempt(t('Chưa thu hồi được'), async () => {
      await call('cookies.revoke', { owner, host });
      return true;
    });
    if (done)
      toast(t('“{name}” không còn đọc được cookie của {host}', { name, host }), { kind: 'ok' });
  };
  return (
    <li>
      <span className={styles.words}>
        {t('“{name}” đọc được cookie của {host}', { name, host })}
        <span className={styles.when}>{t('cho phép {when}', { when: formatAgo(at) })}</span>
      </span>
      <Button
        size="sm"
        onClick={() => void revoke()}
        aria-label={t('Thu hồi quyền đọc cookie {host} của {name}', { name, host })}
      >
        {t('Thu hồi')}
      </Button>
    </li>
  );
}
