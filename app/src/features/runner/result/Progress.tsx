import clsx from 'clsx';
import { useEffect, useState } from 'react';
import type { RunCounts } from '@/engine/api';
import { momentOf, useToday } from '@/features/parts/days';
import { formatNumber, fromEngine, sentence, t } from '@/i18n';
import { formatMs } from '@/i18n/units';
import { showAsks } from '@/state/asks';
import { Button } from '@/ui/Button';
import { namedOr } from '@/ui/ItemName';
import { Banner } from '@/ui/Notice';
import { Tooltip } from '@/ui/Tooltip';
import type { Loaded } from '../runs';
import { useWaiting, waitingWords } from '../waiting';
import { stateWords } from '../words';
import styles from './Progress.module.css';

/** How far the run is: progress bar, time, rate and the running request. */
export function Progress({ loaded }: { loaded: Loaded }) {
  const { entry, items, now, summary } = loaded;
  const { counts, state, at, environmentName } = entry;
  const isRunning = state === 'running';
  const elapsed = useElapsed(entry.elapsed, isRunning);
  const today = useToday();
  const { label, tone, icon: Icon } = stateWords(entry);
  const speed = elapsed > 0 ? counts.done / (elapsed / 1000) : 0;
  const current = now === null ? undefined : items[now];
  const waiting = useWaiting([entry.id]);
  const [asked] = waiting;
  return (
    <>
      <div className={styles.head}>
        <div className={styles.words}>
          <span className={clsx(styles.state, styles[tone])}>
            <Icon size={15} aria-hidden />
            {label}
          </span>
          <span className={styles.fact}>
            {t('{done}/{total} requests', {
              done: formatNumber(counts.done),
              total: formatNumber(counts.planned),
            })}
          </span>
          <span className={styles.fact}>{formatMs(elapsed)}</span>
          {speed > 0 && (
            <span className={styles.fact}>
              {t('{speed} requests/s', { speed: formatNumber(speed, speed < 10 ? 1 : 0) })}
            </span>
          )}
          {isRunning && current && (
            <span className={styles.now}>
              {t('Running {name}', { name: namedOr(current.name) })}
            </span>
          )}
          {!isRunning && (
            <span className={styles.now}>
              {[momentOf(at, today), environmentName].filter(Boolean).join(', ')}
            </span>
          )}
        </div>
        <Bar counts={counts} isRunning={isRunning} />
      </div>
      {asked && (
        <Banner
          kind="warn"
          actions={
            <Button size="sm" variant="primary" onClick={() => showAsks(waiting)}>
              {t('Answer')}
            </Button>
          }
        >
          {waitingWords(asked)}
        </Banner>
      )}
      {lostItsVariables(loaded) && (
        <Banner kind="warn">
          {t(
            'Stopped while several iterations were running at the same time, so the variable changes of the unfinished collection were not kept.',
          )}
        </Banner>
      )}
      {summary?.writeError && (
        <Banner kind="error">
          {t("Some results couldn't be written to disk: {why}", {
            why: fromEngine(summary.writeError),
          })}
        </Banner>
      )}
      {summary?.stoppedBy && <Banner kind="warn">{sentence(summary.stoppedBy)}</Banner>}
    </>
  );
}

/**
 * Keeping variables that the engine could not keep, because it stopped while several iterations ran together.
 */
function lostItsVariables({ entry, setup }: Loaded): boolean {
  const { config, only, iterations } = setup;
  const rounds = new Set(only.map(({ iteration }) => iteration)).size || iterations;
  return entry.state === 'stopped' && config.keepVariables && config.threads > 1 && rounds > 1;
}

/** Events arrive every 100 ms when there are new rows, while a slow request still needs the clock to run. */
function useElapsed(known: number, isRunning: boolean): number {
  const [state, setState] = useState({ known, since: Date.now(), now: Date.now() });
  if (state.known !== known) setState({ known, since: Date.now(), now: Date.now() });
  useEffect(() => {
    if (!isRunning) return;
    const timer = setInterval(() => setState((old) => ({ ...old, now: Date.now() })), 250);
    return () => clearInterval(timer);
  }, [isRunning]);
  return isRunning ? known + Math.max(0, state.now - state.since) : known;
}

function Bar({ counts, isRunning }: { counts: RunCounts; isRunning: boolean }) {
  const { planned, done, passed, failed, errors, skipped } = counts;
  const total = Math.max(planned, done, 1);
  const parts = [
    { id: 'passed', count: passed, label: t('Passed') },
    { id: 'failed', count: failed, label: t('Failed') },
    { id: 'error', count: errors, label: t('Send errors') },
    { id: 'skipped', count: skipped, label: t('Skipped') },
    { id: 'rest', count: total - done, label: isRunning ? t('Remaining') : t('Not run') },
  ].filter(({ count }) => count > 0);
  const words = parts.map(({ label, count }) => `${label} ${formatNumber(count)}`).join(', ');
  return (
    <Tooltip content={words}>
      <div
        role="progressbar"
        aria-label={t('Progress')}
        aria-valuemin={0}
        aria-valuemax={total}
        aria-valuenow={done}
        aria-valuetext={words}
        className={styles.bar}
      >
        {parts.map(({ id, count }) => (
          <span key={id} className={styles[id]} style={{ flexGrow: count }} />
        ))}
      </div>
    </Tooltip>
  );
}
