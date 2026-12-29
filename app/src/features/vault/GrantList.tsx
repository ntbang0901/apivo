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

/** Collections whose scripts may use the vault without asking. */
export function GrantList() {
  const { grants, problem } = useGrants();
  const isNever = useSettings((settings) => settings.vault.scripts === 'never');
  if (problem) return <EmptyState title={t("Couldn't read script access")}>{problem}</EmptyState>;
  if (!grants) return <Waiting />;
  return (
    <div className={styles.grants}>
      {isNever && (
        <Banner
          kind="warn"
          actions={
            <Button size="sm" onClick={() => openSettings('vault')}>
              {t('Open settings')}
            </Button>
          }
        >
          {t('All scripts are blocked from the vault, including the collections below.')}
        </Banner>
      )}
      <p className={styles.about}>
        {t(
          'The app asks you before a script uses pm.vault. Collections you always allow are listed here. A script changed outside the app has to ask again.',
        )}
      </p>
      {grants.length === 0 ? (
        <p className={styles.note}>{t('No collections are always allowed yet.')}</p>
      ) : (
        <ul className={styles.list} aria-label={t('Script access')}>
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
    const done = await attempt(t("Couldn't revoke access"), async () => {
      await call('vault.revoke', { workspace, owner });
      return true;
    });
    if (done) {
      toast(t('Revoked access for “{name}”', { name }), {
        kind: 'ok',
        description: t('The app will ask again next time its scripts use the vault.'),
      });
    }
  };
  const where = workspaceName ?? t('Workspace no longer in the app');
  return (
    <li className={styles.grant}>
      <div className={styles.words}>
        <div className={styles.name} title={name}>
          {name}
        </div>
        <div className={styles.note}>
          {t('{workspace}, allowed {when}', { workspace: where, when: formatAgo(at) })}
        </div>
      </div>
      <Button
        size="sm"
        onClick={() => void revoke()}
        aria-label={t('Revoke access for {name}', { name })}
      >
        {t('Revoke')}
      </Button>
    </li>
  );
}
