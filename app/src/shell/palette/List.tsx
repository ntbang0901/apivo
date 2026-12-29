import { useVirtualizer } from '@tanstack/react-virtual';
import clsx from 'clsx';
import { type MouseEvent, useEffect, useRef } from 'react';
import { t } from '@/i18n';
import { Kbd } from '@/ui/Kbd';
import type { Entry } from './entries';
import type { Group } from './find';
import styles from './List.module.css';

type Row =
  | { type: 'head'; title: string }
  | { type: 'line' }
  | { type: 'entry'; entry: Entry; index: number };

/** Open normally, open in the side group, or open and send. */
export type Way = 'open' | 'beside' | 'send';

/** Clicking elsewhere with a modifier always means opening another, so do not send here either. */
const wayOfClick = ({ metaKey, ctrlKey, altKey }: MouseEvent): Way =>
  metaKey || ctrlKey || altKey ? 'beside' : 'open';

export function layOut(groups: Group[]): { rows: Row[]; entries: Entry[] } {
  const rows: Row[] = [];
  const entries: Entry[] = [];
  for (const group of groups) {
    if (!group.entries.length) continue;
    if (group.title) rows.push({ type: 'head', title: group.title });
    else if (rows.length) rows.push({ type: 'line' });
    for (const entry of group.entries) {
      rows.push({ type: 'entry', entry, index: entries.length });
      entries.push(entry);
    }
  }
  return { rows, entries };
}

const HEIGHTS = { head: 26, entry: 32, line: 9 };
const PADDING = 6;

interface ListProps {
  rows: Row[];
  current: number;
  onPoint: (entry: Entry) => void;
  onChoose: (entry: Entry, way: Way) => void;
}

export function List({ rows, current, onPoint, onChoose }: ListProps) {
  const box = useRef<HTMLDivElement>(null);
  const list = useVirtualizer({
    count: rows.length,
    getScrollElement: () => box.current,
    estimateSize: (index) => HEIGHTS[rows[index]?.type ?? 'entry'],
    overscan: 8,
    paddingStart: PADDING,
    paddingEnd: PADDING,
    scrollPaddingStart: HEIGHTS.head + PADDING,
    scrollPaddingEnd: PADDING,
  });
  // Changing the search text changes row heights, so old measurements cannot be reused.
  // biome-ignore lint/correctness/useExhaustiveDependencies: new `rows` mean measure again
  useEffect(() => {
    list.measure();
  }, [rows, list]);
  useEffect(() => {
    const at = rows.findIndex((row) => row.type === 'entry' && row.index === current);
    if (at >= 0) list.scrollToIndex(current === 0 ? 0 : at);
  }, [rows, current, list]);

  return (
    <div
      ref={box}
      id="palette"
      role="listbox"
      aria-label={t('Results')}
      className={styles.list}
      style={{ height: list.getTotalSize() }}
    >
      <div style={{ height: list.getTotalSize() }}>
        {list.getVirtualItems().map(({ index: at, start, size }) => {
          const row = rows[at];
          if (!row) return null;
          const place = { transform: `translateY(${start}px)`, height: size };
          if (row.type === 'head') {
            return (
              <div
                key={`head ${row.title}`}
                role="presentation"
                className={styles.head}
                style={place}
              >
                {row.title}
              </div>
            );
          }
          if (row.type === 'line') {
            return <div key="line" role="presentation" className={styles.line} style={place} />;
          }
          const { entry, index } = row;
          return (
            // biome-ignore lint/a11y/useKeyWithClickEvents: arrows and Enter are handled by the search box above
            <div
              key={entry.key}
              id={`palette-${index}`}
              role="option"
              tabIndex={-1}
              aria-selected={index === current}
              aria-disabled={!entry.run}
              className={clsx(styles.row, index === current && styles.current)}
              style={place}
              onPointerMove={() => onPoint(entry)}
              onClick={(event) => onChoose(entry, wayOfClick(event))}
            >
              <span className={styles.picture}>{entry.picture()}</span>
              <span className={styles.title}>{entry.title}</span>
              <span className={clsx(styles.detail, entry.active && styles.active)}>
                {entry.detail}
              </span>
              {entry.shortcut && <Kbd keys={entry.shortcut} />}
            </div>
          );
        })}
      </div>
    </div>
  );
}
