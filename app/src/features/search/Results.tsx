import { useVirtualizer } from '@tanstack/react-virtual';
import clsx from 'clsx';
import { type KeyboardEvent, useEffect, useRef } from 'react';
import type { SearchItem } from '@/engine/api';
import { formatNumber, t } from '@/i18n';
import { openRow } from './open';
import { Hit, Item } from './ResultRow';
import styles from './Results.module.css';
import { choiceOf, isOn, type Row } from './rows';
import { choose, useSearch } from './state';

const HEIGHTS = { item: 28, hit: 44, more: 28 };

interface Props {
  rows: Row[];
  cursor: string | null;
  onCursor: (key: string) => void;
  onKeyDown: (event: KeyboardEvent) => void;
}

const fold = ({ id }: SearchItem, closed: boolean) =>
  useSearch.setState(({ folded: { [id]: _, ...rest } }) => ({
    folded: closed ? { ...rest, [id]: true } : rest,
  }));

export function Results({ rows, cursor, onCursor, onKeyDown }: Props) {
  const box = useRef<HTMLDivElement>(null);
  const { folded, skipped, next } = useSearch();
  const list = useVirtualizer({
    count: rows.length,
    getScrollElement: () => box.current,
    estimateSize: (index) => HEIGHTS[rows[index]?.type ?? 'hit'],
    overscan: 10,
    getItemKey: (index) => rows[index]?.key ?? index,
  });
  const at = rows.findIndex(({ key }) => key === cursor);
  useEffect(() => {
    if (at >= 0) list.scrollToIndex(at);
  }, [at, list]);

  const press = (event: KeyboardEvent) => {
    if (event.target !== event.currentTarget) return;
    const row = rows[at];
    if (row && event.key === ' ' && next !== null) {
      event.preventDefault();
      const isChosen =
        row.type === 'hit' ? isOn(row, skipped) : choiceOf(row.item, skipped) !== 'none';
      choose(row, !isChosen);
    } else if (row && (event.key === 'ArrowLeft' || event.key === 'ArrowRight')) {
      event.preventDefault();
      fold(row.item, event.key === 'ArrowLeft');
      onCursor(row.item.id);
    } else onKeyDown(event);
  };

  return (
    <div
      ref={box}
      id="search-results"
      role="tree"
      tabIndex={0}
      aria-label={t('Results')}
      aria-activedescendant={at >= 0 ? `found-${at}` : undefined}
      className={styles.list}
      onKeyDown={press}
    >
      <div className={styles.space} style={{ height: list.getTotalSize() }}>
        {list.getVirtualItems().map(({ index, key, start, size }) => {
          const row = rows[index];
          if (!row) return null;
          return (
            // biome-ignore lint/a11y/useKeyWithClickEvents: keys are handled by the list and the search box
            <div
              key={key}
              id={`found-${index}`}
              role="treeitem"
              tabIndex={-1}
              aria-level={row.type === 'item' ? 1 : 2}
              aria-selected={row.key === cursor}
              aria-expanded={row.type === 'item' ? !folded[row.item.id] : undefined}
              className={clsx(styles.row, styles[row.type])}
              style={{ transform: `translateY(${start}px)`, height: size }}
              onClick={() => {
                onCursor(row.key);
                if (row.type === 'item') fold(row.item, !folded[row.item.id]);
                else if (row.type === 'hit') void openRow(row, true);
              }}
            >
              {row.type === 'item' && (
                <Item row={row} closed={Boolean(folded[row.item.id])} skipped={skipped} />
              )}
              {row.type === 'hit' && <Hit row={row} skipped={skipped} />}
              {row.type === 'more' && (
                <span>
                  {t('and {count} more {count:match|matches}', { count: formatNumber(row.count) })}
                </span>
              )}
            </div>
          );
        })}
      </div>
    </div>
  );
}
