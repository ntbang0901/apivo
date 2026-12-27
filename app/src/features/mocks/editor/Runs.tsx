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
  ({ app: t('Trong app'), cli: t('Dòng lệnh'), run: t('Lần chạy collection') })[run.source] ??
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
      <EmptyState icon={History} title={t('Chưa chạy lần nào')}>
        {t('Mỗi lần chạy mock giữ lại log riêng ở đây.')}
      </EmptyState>
    );
  }
  const remove = async (id: number) => {
    const done = await attempt(t('Chưa xóa được'), async () => {
      await call('mock.removeRuns', { ids: [id] });
      return true;
    });
    if (!done) return;
    undoable(t('Đã xóa một lần chạy'), () =>
      attempt(t('Chưa hoàn tác được'), () => call('mock.restoreRuns', { ids: [id] })),
    );
  };
  return (
    <ul className={styles.list} aria-label={t('Các lần chạy')}>
      {value.map((run) => (
        <li key={run.id} className={styles.row}>
          <span>{formatDate(run.at, { dateStyle: 'medium', timeStyle: 'medium' })}</span>
          <span>{source(run)}</span>
          <span className="mono">:{run.port}</span>
          <span>
            {t('{count} lời gọi', { count: run.counts.total })}
            {run.counts.unmatched > 0 && (
              <>
                {' · '}
                {hasState
                  ? t('{count} trả 404', { count: run.counts.unmatched })
                  : t('{count} không khớp', { count: run.counts.unmatched })}
              </>
            )}
          </span>
          <span>
            {run.state === 'running' && <Badge tone="ok">{t('Đang chạy')}</Badge>}
            {run.state === 'interrupted' && <Badge tone="warn">{t('Bị ngắt')}</Badge>}
          </span>
          <span className={styles.buttons}>
            {hasState && run.source === 'app' && run.state !== 'running' && (
              <Button size="sm" icon={Database} onClick={() => showState(mock, run.id)}>
                {t('Xem state')}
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
              {t('Xem log')}
            </Button>
          </span>
          <IconButton
            label={t('Xóa lần chạy')}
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
