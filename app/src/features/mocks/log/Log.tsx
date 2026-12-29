import { useVirtualizer } from '@tanstack/react-virtual';
import clsx from 'clsx';
import { ArrowUp, Eraser, ListFilter, ScrollText } from 'lucide-react';
import { useEffect, useId, useRef, useState } from 'react';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { useRefreshed } from '@/features/parts/useLoaded';
import { formatDate, t } from '@/i18n';
import { Button, IconButton } from '@/ui/Button';
import { confirm } from '@/ui/dialogs';
import { Banner, EmptyState } from '@/ui/Notice';
import { look, useMocks, useRunningMock } from '../state';
import { useVersion } from '../useVersion';
import { CallDetail } from './CallDetail';
import { Filters, type LogFilter, NO_FILTER } from './Filters';
import styles from './Log.module.css';
import { Row } from './Row';
import { useCalls } from './useCalls';

const ROW = 28;

export function Log({ mock }: { mock: string }) {
  const looking = useMocks(({ looking }) => looking[mock]);
  const running = useRunningMock(mock);
  const version = useVersion('mocksChanged', 'resync');
  // A command line mock starting or stopping is only seen through the listening port.
  const { value: runs } = useRefreshed(`${mock} ${version} ${running?.port}`, () =>
    call('mock.runs', { mock }),
  );
  const run = looking?.run ?? running?.run ?? runs?.[0]?.id ?? null;
  const [filter, setFilter] = useState<LogFilter>(NO_FILTER);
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
  const own = useId();
  const idOf = (seq: number) => `${own}-${seq}`;
  const isShown = items.some(({ index }) => rows[index]?.seq === selected);
  const lastShown = items.at(-1)?.index ?? 0;
  // biome-ignore lint/correctness/useExhaustiveDependencies: only read more when scrolled near the end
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
      title: t('Delete the whole log of this run?'),
      message: t('Deleted lines cannot be brought back.'),
      confirmLabel: t('Delete log'),
      danger: true,
    });
    if (!sure) return;
    await attempt(t("Couldn't delete it"), () => call('mock.clear', { run }));
    select(null);
    latest();
  };

  if (run === null) {
    return (
      <EmptyState icon={ScrollText} title={t('No log yet')}>
        {t('Run the mock, then call its URL. Each call appears as a line.')}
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
          {t('Filter')}
        </Button>
        <span className={styles.about}>
          {shownRun &&
            t('Run at {time}', {
              time: formatDate(shownRun.at, { dateStyle: 'short', timeStyle: 'short' }),
            })}
          {dropped > 0 && (
            <>
              {' '}
              ·{' '}
              {t('dropped {count} {count:line|lines} because calls came too fast', {
                count: dropped,
              })}
            </>
          )}
        </span>
        {running && running.run !== null && running.run !== run && (
          <Button size="sm" onClick={() => look(mock, { run: running.run, seq: null })}>
            {t('View the current run')}
          </Button>
        )}
        <IconButton label={t('Delete log')} icon={Eraser} size="sm" onClick={() => void clear()} />
      </div>
      {isFiltering && <Filters value={filter} onChange={setFilter} />}
      {problem && <Banner kind="error">{problem}</Banner>}
      {waiting > 0 && (
        <Button size="sm" icon={ArrowUp} className={styles.waiting} onClick={backToTop}>
          {t('{count} new {count:call|calls}', { count: waiting })}
        </Button>
      )}
      <div className={clsx(styles.panes, selected !== null && styles.open)}>
        <div
          ref={scroller}
          className={styles.scroller}
          role="listbox"
          aria-label={t('Mock log')}
          tabIndex={0}
          aria-activedescendant={isShown && selected !== null ? idOf(selected) : undefined}
          onKeyDown={move}
          onScroll={({ currentTarget }) => setAway(currentTarget.scrollTop > ROW)}
        >
          {isReady && !rows.length && !problem && (
            <p className={styles.none}>
              {filter === NO_FILTER ? t('No calls yet.') : t('No call matches the filter.')}
            </p>
          )}
          <div style={{ height: list.getTotalSize(), position: 'relative' }}>
            {items.map(({ index, start }) => {
              const row = rows[index];
              return (
                row && (
                  <Row
                    key={row.seq}
                    id={idOf(row.seq)}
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
