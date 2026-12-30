import type { ServerStatus } from '@/engine/api';
import { sentence, t } from '@/i18n';
import { formatBytes } from '@/i18n/units';
import { Banner } from '@/ui/Notice';
import { Card } from '../Parts';
import styles from '../server.module.css';
import { momentOf, spanOf } from '../words';
import { checkName } from './checks';
import own from './upkeep.module.css';

const bytes = (size: number | null) => (size === null ? t('Not known') : formatBytes(size));

export function Health({ status }: { status: ServerStatus }) {
  const wrong = status.checks.filter((check) => !check.ok);
  return (
    <>
      <div className={styles.cards}>
        <Card
          name={t('Running for')}
          value={status.runningFor === null ? t('Not known') : spanOf(status.runningFor)}
        />
        <Card
          name={t('Free disk')}
          value={bytes(status.diskFree)}
          note={
            status.diskTotal === null
              ? ''
              : t('of {total}', { total: formatBytes(status.diskTotal) })
          }
        />
        <Card
          name={t('Data')}
          value={formatBytes(status.dataBytes)}
          note={t('{count} {count:workspace|workspaces}', { count: status.workspaces })}
        />
        <Card name={t('Server memory')} value={bytes(status.memory)} />
      </div>
      <section className={styles.section} aria-label={t('Checks')}>
        <h3 className={styles.subtitle}>{t('Checks')}</h3>
        {wrong.length === 0 ? (
          <p className={own.line}>
            {t('All {count} checks passed.', { count: status.checks.length })}
          </p>
        ) : (
          wrong.map((check) => (
            <Banner key={check.id} kind="warn">
              <strong>{checkName(check.id)}</strong>
              <div>{sentence(check.message)}</div>
              {check.fix && <div className={styles.dim}>{sentence(check.fix)}</div>}
            </Banner>
          ))
        )}
      </section>
      {status.errors.length > 0 && (
        <section className={styles.section} aria-label={t('Recent errors')}>
          <h3 className={styles.subtitle}>{t('Recent errors')}</h3>
          <ul className={`${styles.list} selectable`}>
            {status.errors.map((problem) => (
              <li key={`${problem.at} ${problem.request ?? problem.message}`}>
                <span className={styles.dim}>{momentOf(problem.at)}</span>{' '}
                {sentence(problem.message)}
                {problem.request && (
                  <span className={styles.mono}> {t('request {id}', { id: problem.request })}</span>
                )}
              </li>
            ))}
          </ul>
        </section>
      )}
    </>
  );
}
