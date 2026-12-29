import { useVirtualizer } from '@tanstack/react-virtual';
import clsx from 'clsx';
import { Copy, Radio } from 'lucide-react';
import { type KeyboardEvent, useEffect, useId, useRef, useState } from 'react';
import type { EventPage, StreamEvent, ViewOf } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { formatNumber, t } from '@/i18n';
import { formatMs } from '@/i18n/units';
import { useHeld } from '@/state/held';
import { IconButton } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { EmptyState } from '@/ui/Notice';
import { Select } from '@/ui/Select';
import { SearchField } from '@/ui/TextField';
import { toastError } from '@/ui/toast';
import { OpenedValue } from '../../../parts/table/OpenedValue';
import { usePages } from '../../../parts/table/pages';
import { leaveAt, takePlace } from '../../live/place';
import { useReread } from '../../useReread';
import { LoadFailed } from '../LoadFailed';
import styles from './EventsView.module.css';

const PAGE = 100;
const ROW = 28;
const TYPING = 150;
const NEAR_END = 24;

interface Kept {
  kind: string | null;
  typed: string;
  chosen: number | null;
}

/** Đang lọc và xem gì ở mỗi response, để nhận xong không phải làm lại. */
const kept = new Map<string, Kept>();
const MOST_KEPT = 20;

function keep(id: string, state: Kept): void {
  kept.delete(id);
  kept.set(id, state);
  if (kept.size > MOST_KEPT) kept.delete(kept.keys().next().value ?? '');
}

interface Props {
  view: ViewOf;
  /** Số sự kiện đã về khi response còn đang nhận. */
  live?: number;
}

/** Các sự kiện của một `text/event-stream`, kể cả khi còn đang về. */
export function EventsView({ view, live }: Props) {
  const box = useRef<HTMLDivElement>(null);
  const [info, setInfo] = useHeld<Omit<EventPage, 'page'> | null>('events info', null, view.id);
  const before = kept.get(view.id);
  const [kind, setKind] = useState<string | null>(before?.kind ?? null);
  const [typed, setTyped] = useState(before?.typed ?? '');
  const [filter, setFilter] = useState(typed.trim());
  const [chosen, setChosen] = useState<number | null>(before?.chosen ?? null);
  /** Đang xem cuối danh sách nên sự kiện mới đến thì cuộn theo. */
  const follows = useRef(live !== undefined);
  const top = useRef(0);
  useEffect(() => {
    const since = Date.now();
    return () => leaveAt('events', view.id, follows.current ? 'end' : top.current, since);
  }, [view.id]);
  useEffect(() => keep(view.id, { kind, typed, chosen }), [view.id, kind, typed, chosen]);
  const [problem, setProblem] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  const rowId = useId();
  useEffect(() => {
    const timer = setTimeout(() => setFilter(typed.trim()), TYPING);
    return () => clearTimeout(timer);
  }, [typed]);
  const wanted = { view, filter, ...(kind === null ? {} : { kind }) };
  const key = JSON.stringify(wanted);
  const asked = useRef(key);
  useReread(`${attempt} ${key}`, live, async (isGone) => {
    try {
      const page = await call('response.events', { ...wanted, from: 0, count: 0 });
      if (isGone()) return;
      setInfo(page);
      setProblem(null);
      // Đổi bộ lọc thì số thứ tự cũ chỉ vào sự kiện khác.
      if (asked.current !== key) {
        asked.current = key;
        setChosen(null);
        if (!follows.current) box.current?.scrollTo({ top: 0 });
      }
    } catch (error) {
      if (!isGone()) setProblem(errorMessage(error));
    }
  });
  const count = info?.found ?? 0;
  const load = async (from: number, size: number) => {
    const { page } = await call('response.events', { ...wanted, from, count: size });
    return page;
  };
  const pages = usePages(key, PAGE, load, count);
  const rows = useVirtualizer({
    count,
    getScrollElement: () => box.current,
    estimateSize: () => ROW,
    overscan: 12,
  });
  const seen = rows.getVirtualItems();
  const [firstSeen, lastSeen] = [seen[0]?.index ?? 0, seen.at(-1)?.index ?? 0];
  // biome-ignore lint/correctness/useExhaustiveDependencies: `pages` đổi mỗi lần vẽ
  useEffect(() => {
    if (count) pages.want(firstSeen, lastSeen);
  }, [firstSeen, lastSeen, count, key]);
  useEffect(() => {
    if (!count) return;
    const place = takePlace('events', view.id);
    if (follows.current || place === 'end') rows.scrollToIndex(count - 1, { align: 'end' });
    else if (place && box.current) box.current.scrollTop = place;
  }, [count, rows, view.id]);
  const failure = problem !== null && (
    <LoadFailed message={problem} onRetry={() => setAttempt(attempt + 1)} />
  );
  if (!info) return failure;
  if (!info.total) {
    return live !== undefined ? (
      <EmptyState icon={Radio} title={t('No events yet')}>
        {t('Events show here as soon as the server sends them.')}
      </EmptyState>
    ) : (
      <EmptyState icon={Radio} title={t('No events')}>
        {t('The server closed the connection without sending an event. Try the Raw view.')}
      </EmptyState>
    );
  }
  const keyDown = (event: KeyboardEvent) => {
    const step = {
      ArrowDown: 1,
      ArrowUp: -1,
      PageDown: 10,
      PageUp: -10,
      Home: -count,
      End: count,
    }[event.key];
    if (!step || !count) return;
    event.preventDefault();
    follows.current = live !== undefined && event.key === 'End';
    const next = Math.max(0, Math.min(count - 1, (chosen ?? -1) + step));
    setChosen(next);
    rows.scrollToIndex(next);
  };
  const current = chosen === null ? undefined : pages.at(chosen);
  return (
    <div className={styles.events}>
      {failure}
      <div className={styles.bar}>
        <SearchField
          label={t('Search events')}
          value={typed}
          onChange={setTyped}
          className={styles.search}
        />
        <Select<string | null>
          size="sm"
          label={t('Event type')}
          value={kind}
          options={[
            { value: null, label: t('All types') },
            ...info.kinds.map(({ name, count }) => ({
              value: name,
              label: `${name} (${formatNumber(count)})`,
            })),
          ]}
          onChange={setKind}
        />
        <span role="status" className={styles.count}>
          {info.found === info.total
            ? t('{count} {count:event|events}', { count: formatNumber(info.total) })
            : t('{found} of {count} events', {
                found: formatNumber(info.found),
                count: formatNumber(info.total),
              })}
        </span>
      </div>
      <div
        ref={box}
        role="listbox"
        tabIndex={0}
        aria-label={t('Events')}
        aria-activedescendant={chosen === null ? undefined : `${rowId}-${chosen}`}
        className={styles.list}
        onKeyDown={keyDown}
        onScroll={({ currentTarget: list }) => {
          const { scrollTop, scrollHeight, clientHeight } = list;
          // Khung thấp lại hay danh sách dài thêm thì đáy lùi xa mà chưa ai cuộn đi đâu.
          if (scrollHeight - scrollTop - clientHeight < NEAR_END)
            follows.current = live !== undefined;
          else if (scrollTop < top.current) follows.current = false;
          top.current = scrollTop;
        }}
      >
        <div role="presentation" className={styles.space} style={{ height: rows.getTotalSize() }}>
          {seen.map(({ index, start }) => {
            const event = pages.at(index);
            return (
              // biome-ignore lint/a11y/useKeyWithClickEvents: mũi tên do cả danh sách nhận
              <div
                key={index}
                id={`${rowId}-${index}`}
                role="option"
                tabIndex={-1}
                aria-selected={index === chosen}
                className={clsx(styles.row, index === chosen && styles.chosen)}
                style={{ transform: `translateY(${start}px)` }}
                onClick={() => {
                  // Đang đọc một sự kiện thì sự kiện mới không được kéo nó đi mất.
                  follows.current = false;
                  setChosen(index === chosen ? null : index);
                }}
              >
                <span className={styles.number}>{event ? formatNumber(event.index + 1) : ''}</span>
                {event?.at != null && (
                  <span className={styles.at} title={t('Arrived this long after the headers')}>
                    +{formatMs(event.at)}
                  </span>
                )}
                <span className={styles.kind}>{event?.kind}</span>
                <span className={styles.data}>{event?.data}</span>
              </div>
            );
          })}
        </div>
        {!count && <div className={styles.none}>{t('No matching events')}</div>}
      </div>
      {current && <Detail key={current.index} view={view} event={current} />}
    </div>
  );
}

function Detail({ view, event }: { view: ViewOf; event: StreamEvent }) {
  const [data, setData] = useState(event.cut ? null : event.data);
  useEffect(() => {
    if (!event.cut) return;
    call('response.event', { view, index: event.index }).then(setData, (error) =>
      toastError(t("Couldn't read the events"), error),
    );
  }, [view, event]);
  return (
    <section className={styles.detail} aria-label={t('Event details')}>
      <header>
        <b>{event.kind}</b>
        {event.at !== null && <span>+{formatMs(event.at)}</span>}
        {event.id && <span>id: {event.id}</span>}
        {event.retry !== null && (
          <span>{t('Reconnect after {time}', { time: formatMs(event.retry) })}</span>
        )}
        {event.unfinished && (
          <span>{t('The connection closed before this event was complete')}</span>
        )}
        <IconButton
          label={t('Copy data')}
          icon={Copy}
          size="sm"
          disabled={data === null}
          onClick={() => void copyText(data ?? '')}
        />
      </header>
      <div className={styles.content}>{data !== null && <OpenedValue text={data} />}</div>
    </section>
  );
}
