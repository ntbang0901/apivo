import { useVirtualizer } from '@tanstack/react-virtual';
import clsx from 'clsx';
import { Check, ChevronDown, ChevronRight } from 'lucide-react';
import { type KeyboardEvent, useRef, useState } from 'react';
import type { SpecChange } from '@/engine/api';
import { t } from '@/i18n';
import { namedOr } from '@/ui/ItemName';
import { MethodLabel } from '@/ui/Labels';
import { Checkbox } from '@/ui/Toggle';
import {
  answerOf,
  type Choices,
  type Group,
  groupOf,
  groupTitle,
  hasBox,
  isTaken,
  keyOf,
  rowsOf,
} from './choices';
import styles from './specification.module.css';
import { sentenceOf } from './words';

const ROW = 28;
/** How far each key goes among the changes. */
const STEPS: Record<string, number> = {
  ArrowDown: 1,
  ArrowUp: -1,
  PageDown: 10,
  PageUp: -10,
  Home: Number.NEGATIVE_INFINITY,
  End: Number.POSITIVE_INFINITY,
};

interface Props {
  changes: SpecChange[];
  choices: Choices;
  selected: SpecChange | null;
  onSelect: (change: SpecChange) => void;
  onTake: (changes: SpecChange[], isTaken: boolean) => void;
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
  const stop = selected && inView.includes(selected.n) ? selected.n : inView[0];
  const onKeyDown = (event: KeyboardEvent) => {
    const isRow = (event.target as HTMLElement).dataset.change !== undefined;
    if (event.key === ' ' && isRow && selected && hasBox(selected)) {
      event.preventDefault();
      onTake([selected], !isTaken(selected, choices));
      return;
    }
    const step = STEPS[event.key];
    if (!step) return;
    event.preventDefault();
    const shown = rows.flatMap((row, index) =>
      'change' in row ? [{ change: row.change, index }] : [],
    );
    const at = shown.findIndex((one) => one.change.n === selected?.n);
    const next = shown[Math.min(Math.max(at + step, 0), shown.length - 1)];
    if (!next) return;
    onSelect(next.change);
    // The name of the first group comes back with its first row.
    list.scrollToIndex(next === shown[0] ? 0 : next.index);
    requestAnimationFrame(() =>
      scroller.current?.querySelector<HTMLElement>(`[data-change="${next.change.n}"]`)?.focus(),
    );
  };
  return (
    <div ref={scroller} className={styles.list}>
      <ul style={{ height: list.getTotalSize() }} className={styles.rows} onKeyDown={onKeyDown}>
        {drawn.map(({ index, start }) => {
          const row = rows[index];
          if (!row) return null;
          const style = { transform: `translateY(${start}px)` };
          if (!('change' in row)) {
            const Chevron = row.isOpen ? ChevronDown : ChevronRight;
            return (
              <li key={row.group} style={style} className={styles.row}>
                <span className={styles.box}>
                  <TakeGroup {...{ group: row.group, changes, choices, onTake }} />
                </span>
                <button
                  type="button"
                  className={styles.group}
                  aria-expanded={row.isOpen}
                  onClick={() => fold(row.group, row.isOpen)}
                >
                  <Chevron size={14} aria-hidden />
                  <span className={styles.name}>{groupTitle(row.group)}</span>
                  <span className={styles.count}>{row.count}</span>
                </button>
              </li>
            );
          }
          const { change } = row;
          const isLeftOut = choices.leftOut.has(keyOf(change));
          return (
            <li
              key={change.n}
              style={style}
              className={clsx(styles.row, change.n === selected?.n && styles.selected)}
            >
              <span className={styles.box}>
                {hasBox(change) ? (
                  <Checkbox
                    label={t('Take {name}', { name: namedOr(change.name) })}
                    hideLabel
                    skipTab={change.n !== stop}
                    checked={isTaken(change, choices)}
                    onChange={(isChecked) => onTake([change], isChecked)}
                  />
                ) : (
                  <Answered change={change} choices={choices} />
                )}
              </span>
              <button
                type="button"
                className={styles.pick}
                data-change={change.n}
                data-first-focus={change.n === stop || undefined}
                tabIndex={change.n === stop ? 0 : -1}
                aria-current={change.n === selected?.n ? 'true' : undefined}
                onClick={() => onSelect(change)}
                onFocus={() => onSelect(change)}
              >
                <MethodLabel method={change.method} short column />
                <span className={styles.name}>{namedOr(change.name)}</span>
                <span className={styles.sentence}>
                  {isLeftOut ? t("Won't be offered again") : sentenceOf(change)}
                </span>
              </button>
            </li>
          );
        })}
      </ul>
    </div>
  );
}

/** Takes or leaves a whole group at once. */
function TakeGroup(props: Pick<Props, 'changes' | 'choices' | 'onTake'> & { group: Group }) {
  const { group, changes, choices, onTake } = props;
  const inside = changes.filter((one) => groupOf(one) === group && hasBox(one));
  if (!inside.length) return null;
  const count = inside.filter((one) => isTaken(one, choices)).length;
  return (
    <Checkbox
      label={t('Take all: {group}', { group: groupTitle(group) })}
      hideLabel
      checked={count === inside.length}
      indeterminate={count > 0 && count < inside.length}
      onChange={() => onTake(inside, count < inside.length)}
    />
  );
}

/** Marks a decision already made, so the ones left stand out. */
function Answered({ change, choices }: { change: SpecChange; choices: Choices }) {
  const answer = answerOf(change, choices);
  if (!answer) return null;
  const said = answer === 'mine' ? t('Keep mine') : t('Use the specification');
  return (
    <span role="img" aria-label={said} title={said} className={styles.answered}>
      <Check size={14} aria-hidden />
    </span>
  );
}
