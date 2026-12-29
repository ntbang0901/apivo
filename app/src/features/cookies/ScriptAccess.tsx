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
      // If the store cannot be read the whole page already says so.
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

/** Hosts whose cookies scripts may read without asking. Nothing allowed takes no room. */
export function ScriptAccess() {
  const grants = useGrants();
  if (!grants.length) return null;
  return (
    <details className={styles.access}>
      <summary>
        {t('Scripts that can read cookies without asking ({count})', { count: grants.length })}
      </summary>
      <ul aria-label={t('Script access to cookies')}>
        {grants.map((grant) => (
          <Grant key={`${grant.owner} ${grant.host}`} grant={grant} />
        ))}
      </ul>
    </details>
  );
}

function Grant({ grant: { owner, name, host, at } }: { grant: CookieGrantView }) {
  const revoke = async () => {
    const done = await attempt(t("Couldn't revoke access"), async () => {
      await call('cookies.revoke', { owner, host });
      return true;
    });
    if (done)
      toast(t('“{name}” can no longer read the cookies of {host}', { name, host }), { kind: 'ok' });
  };
  return (
    <li>
      <span className={styles.words}>
        {t('“{name}” can read the cookies of {host}', { name, host })}
        <span className={styles.when}>{t('allowed {when}', { when: formatAgo(at) })}</span>
      </span>
      <Button
        size="sm"
        onClick={() => void revoke()}
        aria-label={t('Revoke access to {host} cookies for {name}', { name, host })}
      >
        {t('Revoke')}
      </Button>
    </li>
  );
}
