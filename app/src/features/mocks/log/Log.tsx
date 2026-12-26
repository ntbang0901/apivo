import { useVirtualizer } from '@tanstack/react-virtual';
import clsx from 'clsx';
import { ArrowUp, Eraser, ListFilter, ScrollText } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import type { CallFilter, CallRecord } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { useRefreshed } from '@/features/parts/useLoaded';
import { formatDate, sentence, t } from '@/i18n';
import { formatMs } from '@/i18n/units';
import { Button, IconButton } from '@/ui/Button';
import { confirm } from '@/ui/dialogs';
import { MethodLabel, StatusBadge } from '@/ui/Labels';
import { Banner, EmptyState } from '@/ui/Notice';
import { look, useMocks, useRunningMock } from '../state';
import { useVersion } from '../useVersion';
import { CallDetail } from './CallDetail';
import { Filters, NO_FILTER } from './Filters';
import styles from './Log.module.css';
import { useCalls } from './useCalls';

const ROW = 28;

export function Log({ mock }: { mock: string }) {
  const looking = useMocks(({ looking }) => looking[mock]);
  const running = useRunningMock(mock);
  const version = useVersion('mocksChanged', 'resync');
  // Mock của dòng lệnh bật hay tắt thì chỉ thấy qua cổng đang nghe.
  const { value: runs } = useRefreshed(`${mock} ${version} ${running?.port}`, () =>
    call('mock.runs', { mock }),
  );
  const run = looking?.run ?? running?.run ?? runs?.[0]?.id ?? null;
  const [filter, setFilter] = useState<CallFilter>(NO_FILTER);
  const [isFiltering, setFiltering] = useState(false);
  const [isAway, setAway] = useState(false);
  const selected = looking?.seq ?? null;
  const shownRun = runs?.find((one) => one.id === run);
  const isElsewhere = shownRun?.source === 'cli' && shownRun.state === 'running';
  const calls = useCalls(run, filter, isAway, isElsewhere);
  const { rows, more, problem, isReady, waiting, older, latest } = calls;
  const scroller = useRef<HTMLDivElement>(null);
  const list = useVirtualizer({
    count: rows.length,
    getScrollElement: () => scroller.current,
    estimateSize: () => ROW,
    overscan: 12,
  });
  const items = list.getVirtualItems();
  const lastShown = items.at(-1)?.index ?? 0;
  // biome-ignore lint/correctness/useExhaustiveDependencies: chỉ đọc thêm khi cuộn tới gần cuối
  useEffect(() => {
    if (more && lastShown >= rows.length - 20) older();
  }, [lastShown, more, rows.length]);

  const select = (seq: number | null) => look(mock, { run, seq });
  const backToTop = () => {
    scroller.current?.scrollTo({ top: 0 });
    setAway(false);
    latest();
  };
  const move = (event: React.KeyboardEvent) => {
    if (event.key === 'Escape') return select(null);
    if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return;
    event.preventDefault();
    const at = rows.findIndex((row) => row.seq === selected);
    const next = Math.min(Math.max(at + (event.key === 'ArrowDown' ? 1 : -1), 0), rows.length - 1);
    const row = rows[next];
    if (!row) return;
    select(row.seq);
    list.scrollToIndex(next);
  };
  const clear = async () => {
    if (run === null) return;
    const sure = await confirm({
      title: t('Xóa hết log của lần chạy này?'),
      message: t('Các dòng đã xóa không lấy lại được.'),
      confirmLabel: t('Xóa log'),
      danger: true,
    });
    if (!sure) return;
    await attempt(t('Chưa xóa được'), () => call('mock.clear', { run }));
    select(null);
    latest();
  };

  if (run === null) {
    return (
      <EmptyState icon={ScrollText} title={t('Chưa có log')}>
        {t('Chạy mock rồi gọi vào URL của nó, mỗi lời gọi hiện thành một dòng.')}
      </EmptyState>
    );
  }
  const dropped = running?.run === run ? running.counts.dropped : (shownRun?.counts.dropped ?? 0);
  return (
    <div className={styles.log}>
      <div className={styles.bar}>
        <Button
          size="sm"
          icon={ListFilter}
          aria-expanded={isFiltering}
          onClick={() => setFiltering((old) => !old)}
        >
          {t('Lọc')}
        </Button>
        <span className={styles.about}>
          {shownRun &&
            t('Lần chạy lúc {time}', {
              time: formatDate(shownRun.at, { dateStyle: 'short', timeStyle: 'short' }),
            })}
          {dropped > 0 && <> · {t('bỏ {count} dòng vì tới quá dồn dập', { count: dropped })}</>}
        </span>
        {running && running.run !== null && running.run !== run && (
          <Button size="sm" onClick={() => look(mock, { run: running.run, seq: null })}>
            {t('Xem lần đang chạy')}
          </Button>
        )}
        <IconButton label={t('Xóa log')} icon={Eraser} size="sm" onClick={() => void clear()} />
      </div>
      {isFiltering && <Filters value={filter} onChange={setFilter} />}
      {problem && <Banner kind="error">{problem}</Banner>}
      {waiting > 0 && (
        <Button size="sm" icon={ArrowUp} className={styles.waiting} onClick={backToTop}>
          {t('{count} lời gọi mới', { count: waiting })}
        </Button>
      )}
      <div className={clsx(styles.panes, selected !== null && styles.open)}>
        <div
          ref={scroller}
          className={styles.scroller}
          role="listbox"
          aria-label={t('Log của mock')}
          tabIndex={0}
          onKeyDown={move}
          onScroll={({ currentTarget }) => setAway(currentTarget.scrollTop > ROW)}
        >
          {isReady && !rows.length && !problem && (
            <p className={styles.none}>
              {filter === NO_FILTER
                ? t('Chưa có lời gọi nào.')
                : t('Không lời gọi nào khớp bộ lọc.')}
            </p>
          )}
          <div style={{ height: list.getTotalSize(), position: 'relative' }}>
            {items.map(({ index, start }) => {
              const row = rows[index];
              return (
                row && (
                  <Row
                    key={row.seq}
                    row={row}
                    top={start}
                    isSelected={row.seq === selected}
                    onSelect={() => select(row.seq)}
                  />
                )
              );
            })}
          </div>
        </div>
        {selected !== null && (
          <CallDetail
            key={`${run} ${selected}`}
            run={run}
            seq={selected}
            onClose={() => select(null)}
          />
        )}
      </div>
    </div>
  );
}

interface RowProps {
  row: CallRecord;
  top: number;
  isSelected: boolean;
  onSelect: () => void;
}

function Row({ row, top, isSelected, onSelect }: RowProps) {
  const used =
    row.example?.name ??
    (row.note ? sentence(row.note) : null) ??
    (row.kind === 'system' ? t('Mock tự trả lời') : '');
  return (
    // biome-ignore lint/a11y/useKeyWithClickEvents: phím được nhận ở cả danh sách
    <div
      role="option"
      aria-selected={isSelected}
      tabIndex={-1}
      className={clsx(styles.row, row.kind === 'system' && styles.system)}
      style={{ transform: `translateY(${top}px)` }}
      onClick={onSelect}
    >
      <span className={styles.time}>{formatDate(row.at, { timeStyle: 'medium' })}</span>
      <MethodLabel method={row.method} />
      <span className={clsx(styles.path, 'mono')} title={row.path}>
        {row.path}
      </span>
      {row.status ? <StatusBadge status={row.status} /> : <span>{t('Không trả lời')}</span>}
      <span className={styles.used} title={used}>
        {row.fault ? `${row.fault}. ` : ''}
        {used}
      </span>
      <span className={styles.time}>{formatMs(row.elapsedMs)}</span>
    </div>
  );
}
