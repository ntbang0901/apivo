import { Database, History, ScrollText, Trash2 } from 'lucide-react';
import type { MockRunView } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { undoable } from '@/features/parts/undo';
import { useRefreshed } from '@/features/parts/useLoaded';
import { formatDate, t } from '@/i18n';
import { Button, IconButton } from '@/ui/Button';
import { Badge } from '@/ui/Labels';
import { Banner, EmptyState } from '@/ui/Notice';
import { look, showSection, showState, useRunningMock } from '../state';
import { useVersion } from '../useVersion';
import styles from './Runs.module.css';

const source = (run: MockRunView) =>
  ({ app: t('In the app'), cli: t('Command line'), run: t('Collection run') })[run.source] ??
  run.source;

export function Runs({ mock, hasState }: { mock: string; hasState: boolean }) {
  const version = useVersion('mocksChanged', 'resync');
  const port = useRunningMock(mock)?.port;
  const { value, problem } = useRefreshed(`${mock} ${version} ${port}`, () =>
    call('mock.runs', { mock }),
  );
  if (problem) return <Banner kind="error">{problem}</Banner>;
  if (!value) return null;
  if (!value.length) {
    return (
      <EmptyState icon={History} title={t('Never run yet')}>
        {t('Each time the mock runs, its own log is kept here.')}
      </EmptyState>
    );
  }
  const remove = async (id: number) => {
    const done = await attempt(t("Couldn't delete it"), async () => {
      await call('mock.removeRuns', { ids: [id] });
      return true;
    });
    if (!done) return;
    undoable(t('Deleted one run'), () =>
      attempt(t("Couldn't undo"), () => call('mock.restoreRuns', { ids: [id] })),
    );
  };
  return (
    <ul className={styles.list} aria-label={t('Runs')}>
      {value.map((run) => (
        <li key={run.id} className={styles.row}>
          <span>{formatDate(run.at, { dateStyle: 'medium', timeStyle: 'medium' })}</span>
          <span>{source(run)}</span>
          <span className="mono">:{run.port}</span>
          <span>
            {t('{count} {count:call|calls}', { count: run.counts.total })}
            {run.counts.unmatched > 0 && (
              <>
                {' · '}
                {hasState
                  ? t('{count} answered 404', { count: run.counts.unmatched })
                  : t('{count} unmatched', { count: run.counts.unmatched })}
              </>
            )}
          </span>
          <span>
            {run.state === 'running' && <Badge tone="ok">{t('Running')}</Badge>}
            {run.state === 'interrupted' && <Badge tone="warn">{t('Interrupted')}</Badge>}
          </span>
          <span className={styles.buttons}>
            {hasState && run.source === 'app' && run.state !== 'running' && (
              <Button size="sm" icon={Database} onClick={() => showState(mock, run.id)}>
                {t('View state')}
              </Button>
            )}
            <Button
              size="sm"
              icon={ScrollText}
              onClick={() => {
                look(mock, { run: run.id, seq: null });
                showSection(mock, 'log');
              }}
            >
              {t('View log')}
            </Button>
          </span>
          <IconButton
            label={t('Delete run')}
            icon={Trash2}
            size="sm"
            disabled={run.state === 'running'}
            onClick={() => void remove(run.id)}
          />
        </li>
      ))}
    </ul>
  );
}
