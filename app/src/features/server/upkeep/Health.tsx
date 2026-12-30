import { useState } from 'react';
import type { ServerStatus } from '@/engine/api';
import { sentence, t } from '@/i18n';
import { formatBytes } from '@/i18n/units';
import { Banner } from '@/ui/Notice';
import { Card } from '../Parts';
import styles from '../server.module.css';
import { momentOf, spanOf } from '../words';
import { checkName, OFF_SITE } from './checks';
import own from './upkeep.module.css';

export function FreeDisk({ status }: { status: ServerStatus }) {
  const { diskFree, diskTotal } = status;
  return (
    <Card
      name={t('Free disk')}
      value={diskFree === null ? t('Not known') : formatBytes(diskFree)}
      note={diskTotal === null ? '' : t('of {total}', { total: formatBytes(diskTotal) })}
    />
  );
}

export function Health({ status }: { status: ServerStatus }) {
  const checks = status.checks.filter((check) => check.id !== OFF_SITE);
  const wrong = checks.filter((check) => !check.ok);
  // One put right by something done further down keeps its place, or everything would jump up.
  const [seen, setSeen] = useState<string[]>([]);
  const fresh = wrong.filter((check) => !seen.includes(check.id));
  if (fresh.length > 0) setSeen([...seen, ...fresh.map((check) => check.id)]);
  return (
    <>
      <div className={styles.cards}>
        <Card
          name={t('Running for')}
          value={status.runningFor === null ? t('Not known') : spanOf(status.runningFor)}
        />
        <FreeDisk status={status} />
        <Card
          name={t('Data')}
          value={formatBytes(status.dataBytes)}
          note={t('{count} {count:workspace|workspaces}', { count: status.workspaces })}
        />
        {/* Not every system tells. */}
        {status.memory !== null && (
          <Card name={t('Server memory')} value={formatBytes(status.memory)} />
        )}
      </div>
      <section className={styles.section} aria-label={t('Health checks')}>
        <h3 className={styles.subtitle}>{t('Health checks')}</h3>
        <p className={own.line}>
          {wrong.length === 0
            ? t('All {count} checks passed.', { count: checks.length })
            : t('{passed} of {count} checks passed.', {
                passed: checks.length - wrong.length,
                count: checks.length,
              })}
        </p>
        {checks
          .filter((check) => !check.ok || seen.includes(check.id))
          .map((check) => (
            <Banner key={check.id} kind={check.ok ? 'ok' : 'warn'}>
              <strong>{checkName(check.id)}</strong>
              <div>{sentence(check.message)}</div>
              <div className={own.fix}>
                {check.ok ? t('No longer a problem.') : check.fix && sentence(check.fix)}
              </div>
            </Banner>
          ))}
      </section>
      {status.errors.length > 0 && (
        <section className={styles.section} aria-label={t('Recent errors')}>
          <h3 className={styles.subtitle}>{t('Recent errors')}</h3>
          <ul className={`${styles.list} selectable`}>
            {status.errors.map((problem) => (
              <li key={`${problem.at} ${problem.request ?? problem.message}`} className={own.error}>
                <span className={styles.dim}>{momentOf(problem.at)}</span>
                <span className={own.message}>
                  {sentence(problem.message)}{' '}
                  {problem.request && (
                    <span className={own.request}>
                      {t('request {id}', { id: problem.request })}
                    </span>
                  )}
                </span>
              </li>
            ))}
          </ul>
        </section>
      )}
    </>
  );
}
