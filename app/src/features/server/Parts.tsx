import type { ReactNode } from 'react';
import { t } from '@/i18n';
import { openSettings } from '@/state/settingsPage';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { Skeleton } from '@/ui/Skeleton';
import type { Loaded } from './remote';
import styles from './server.module.css';

export function Heading({ title, children }: { title: string; children?: ReactNode }) {
  return (
    <div className={styles.heading}>
      <h2 className={styles.title}>{title}</h2>
      {children && <div className={styles.actions}>{children}</div>}
    </div>
  );
}

/** What a part of the tab shows while it waits or when the server did not answer. */
export function Answer<T>({
  from,
  children,
}: {
  from: Loaded<T>;
  children: (data: T) => ReactNode;
}) {
  const { data, problem, reload } = from;
  return (
    <>
      {problem && (
        <Banner
          kind="error"
          actions={
            problem.kind === 'noKey' ? (
              <Button size="sm" onClick={() => openSettings('server')}>
                {t('Sign in again')}
              </Button>
            ) : (
              <Button size="sm" onClick={reload}>
                {t('Try again')}
              </Button>
            )
          }
        >
          {problem.message}
        </Banner>
      )}
      {data === undefined ? !problem && <Skeleton /> : children(data)}
    </>
  );
}

export function Badge({ kind, children }: { kind?: 'ok' | 'warn' | 'dim'; children: ReactNode }) {
  return (
    <span className={styles.badge} data-kind={kind}>
      {children}
    </span>
  );
}
