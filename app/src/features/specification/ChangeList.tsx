import { useVirtualizer } from '@tanstack/react-virtual';
import clsx from 'clsx';
import { ChevronDown, ChevronRight } from 'lucide-react';
import { type KeyboardEvent, useRef, useState } from 'react';
import type { SpecChange } from '@/engine/api';
import { t } from '@/i18n';
import { Checkbox } from '@/ui/Toggle';
import { type Choices, type Group, groupTitle, isTaken, rowsOf } from './choices';
import styles from './specification.module.css';
import { sentenceOf } from './words';

const ROW = 28;

interface Props {
  changes: SpecChange[];
  choices: Choices;
  selected: number | null;
  onSelect: (n: number) => void;
  onTake: (change: SpecChange, isTaken: boolean) => void;
}

export function ChangeList({ changes, choices, selected, onSelect, onTake }: Props) {
  // Sample data rarely matters, and there is often a lot of it.
  const [folded, setFolded] = useState<ReadonlySet<Group>>(() => new Set(['sample']));
  const rows = rowsOf(changes, folded);
  const scroller = useRef<HTMLDivElement>(null);
  const list = useVirtualizer({
    count: rows.length,
    getScrollElement: () => scroller.current,
    estimateSize: () => ROW,
    overscan: 12,
    initialRect: { width: 0, height: 20 * ROW },
  });
  const fold = (group: Group, isOpen: boolean) =>
    setFolded((now) => {
      const next = new Set(now);
      if (isOpen) next.add(group);
      else next.delete(group);
      return next;
    });
  const drawn = list.getVirtualItems();
  const inView = drawn.flatMap(({ index }) => {
    const row = rows[index];
    return row && 'change' in row ? [row.change.n] : [];
  });
  // One stop for Tab: passing over every row would show each in turn, and never reach the buttons of
  // the one picked.
  const stop = selected !== null && inView.includes(selected) ? selected : inView[0];
  const move = (event: KeyboardEvent) => {
    if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return;
    event.preventDefault();
    const shown = rows.flatMap((row, index) =>
      'change' in row ? [{ n: row.change.n, index }] : [],
    );
    const at = shown.findIndex((one) => one.n === selected);
    const step = event.key === 'ArrowDown' ? 1 : -1;
    const next = shown[Math.min(Math.max(at + step, 0), shown.length - 1)];
    if (!next) return;
    onSelect(next.n);
    list.scrollToIndex(next.index);
    requestAnimationFrame(() =>
      scroller.current?.querySelector<HTMLElement>(`[data-change="${next.n}"]`)?.focus(),
    );
  };
  return (
    <div ref={scroller} className={styles.list}>
      <ul style={{ height: list.getTotalSize() }} className={styles.rows} onKeyDown={move}>
        {drawn.map(({ index, start }) => {
          const row = rows[index];
          if (!row) return null;
          const style = { transform: `translateY(${start}px)` };
          if (!('change' in row)) {
            const Chevron = row.isOpen ? ChevronDown : ChevronRight;
            return (
              <li key={row.group} style={style} className={styles.row}>
                <button
                  type="button"
                  className={styles.group}
                  aria-expanded={row.isOpen}
                  onClick={() => fold(row.group, row.isOpen)}
                >
                  <Chevron size={14} aria-hidden />
                  {groupTitle(row.group)}
                  <span className={styles.count}>{row.count}</span>
                </button>
              </li>
            );
          }
          const { change } = row;
          const hasBox = change.kind === 'update' || change.kind === 'new';
          return (
            <li
              key={change.n}
              style={style}
              className={clsx(styles.row, change.n === selected && styles.selected)}
            >
              <span className={styles.box}>
                {hasBox && (
                  <Checkbox
                    label={t('Take {name}', { name: change.name })}
                    hideLabel
                    skipTab={change.n !== stop}
                    checked={isTaken(change, choices)}
                    onChange={(isChecked) => onTake(change, isChecked)}
                  />
                )}
              </span>
              <button
                type="button"
                className={styles.pick}
                data-change={change.n}
                tabIndex={change.n === stop ? 0 : -1}
                aria-current={change.n === selected ? 'true' : undefined}
                onClick={() => onSelect(change.n)}
                onFocus={() => onSelect(change.n)}
              >
                <span className={styles.method}>{change.method}</span>
                <span className={styles.name}>{change.name}</span>
                <span className={styles.sentence}>{sentenceOf(change)}</span>
              </button>
            </li>
          );
        })}
      </ul>
    </div>
  );
}
