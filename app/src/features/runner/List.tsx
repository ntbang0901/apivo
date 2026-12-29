import { useVirtualizer } from '@tanstack/react-virtual';
import clsx from 'clsx';
import {
  type ComponentProps,
  type KeyboardEvent,
  type ReactNode,
  useCallback,
  useEffect,
  useId,
  useRef,
} from 'react';
import { ContextMenu, type MenuEntry } from '@/ui/Menu';
import { useAimed } from './aim';
import styles from './List.module.css';

export const ROW = 28;
/**
 * The gap above the first and below the last row. Set in CSS, scrolled positions would be off by exactly
 * this.
 */
const PADDING = 4;

interface Props<T> extends Omit<ComponentProps<'div'>, 'children' | 'onKeyDown'> {
  label: string;
  rows: T[];
  keyOf: (row: T) => string;
  /** The row the keyboard cursor is on. When it changes the list scrolls there. */
  cursor: string | null;
  /** The row's name for screen readers, and whether it is selected. */
  describe: (row: T) => { label: string; selected?: boolean; className?: string | undefined };
  children: (row: T) => ReactNode;
  height?: number;
  many?: boolean;
  /** The name used to promise keyboard focus here. */
  aim?: string;
  /** `false` when the key is not the list's. */
  onKey: (key: string, event: KeyboardEvent) => boolean;
  onPick: (row: T, event: { metaKey: boolean; shiftKey: boolean }) => void;
  onOpen?: (row: T) => void;
  menu?: (row: T) => MenuEntry[];
  /** Extra attributes per row, for example for drag and drop. */
  rowProps?: (row: T) => ComponentProps<'div'>;
}

/** The list draws only visible rows. The whole list is one Tab stop. */
export function List<T>({
  label,
  rows,
  keyOf,
  cursor,
  describe,
  children,
  height = ROW,
  many,
  aim,
  onKey,
  onPick,
  onOpen,
  menu,
  rowProps,
  className,
  ...rest
}: Props<T>) {
  const box = useRef<HTMLDivElement>(null);
  const prefix = useId();
  const list = useVirtualizer({
    count: rows.length,
    getScrollElement: () => box.current,
    estimateSize: () => height,
    overscan: 12,
    paddingStart: PADDING,
    paddingEnd: PADDING,
    scrollPaddingStart: PADDING,
    scrollPaddingEnd: PADDING,
    getItemKey: useCallback(
      (index: number) => (rows[index] ? keyOf(rows[index]) : index),
      [rows, keyOf],
    ),
  });
  useAimed(aim, box);
  const at = cursor === null ? -1 : rows.findIndex((row) => keyOf(row) === cursor);
  // Only scrolls when the cursor moves, not whenever a new row is inserted.
  // biome-ignore lint/correctness/useExhaustiveDependencies: as above
  useEffect(() => {
    if (at >= 0) list.scrollToIndex(at);
  }, [cursor]);
  const rowAt = (target: EventTarget | null) => {
    const found = target instanceof Element ? target.closest<HTMLElement>('[data-index]') : null;
    return found ? rows[Number(found.dataset.index)] : undefined;
  };
  const body = (
    <div
      {...rest}
      ref={box}
      role="listbox"
      tabIndex={0}
      aria-label={label}
      aria-multiselectable={many}
      aria-activedescendant={at >= 0 ? `${prefix}${cursor}` : undefined}
      className={clsx(styles.list, className)}
      onClick={(event) => {
        // A checkbox in the row does its own job.
        if ((event.target as Element).closest('[role="checkbox"], input, label')) return;
        const row = rowAt(event.target);
        if (row) onPick(row, { metaKey: event.metaKey || event.ctrlKey, shiftKey: event.shiftKey });
      }}
      onDoubleClick={(event) => {
        const row = rowAt(event.target);
        if (row) onOpen?.(row);
      }}
      onKeyDown={(event) => {
        if (event.nativeEvent.isComposing || event.target !== event.currentTarget) return;
        if (!onKey(event.key, event)) return;
        event.preventDefault();
        event.stopPropagation();
      }}
    >
      <div role="presentation" className={styles.space} style={{ height: list.getTotalSize() }}>
        {list.getVirtualItems().map(({ index, key, start }) => {
          const row = rows[index];
          if (!row) return null;
          const { label: words, selected = false, className: look } = describe(row);
          return (
            // biome-ignore lint/a11y/useFocusableInteractive: the list holds focus and reports the current row with aria-activedescendant
            <div
              {...rowProps?.(row)}
              key={key}
              id={`${prefix}${keyOf(row)}`}
              role="option"
              aria-label={words}
              aria-selected={selected}
              aria-setsize={rows.length}
              aria-posinset={index + 1}
              data-index={index}
              data-cursor={index === at || undefined}
              className={clsx(styles.row, look)}
              style={{ height, transform: `translateY(${start}px)` }}
            >
              {children(row)}
            </div>
          );
        })}
      </div>
    </div>
  );
  if (!menu) return body;
  return (
    <ContextMenu
      items={(target) => {
        const row = rowAt(target);
        return row ? menu(row) : [];
      }}
    >
      {body}
    </ContextMenu>
  );
}

/** The row arrows, page, home and end keys lead to. `null` when the key does not move. */
export function stepTo<T>(rows: T[], at: number, key: string): T | null {
  const last = rows.length - 1;
  const targets: Record<string, number> = {
    ArrowDown: at + 1,
    ArrowUp: at < 0 ? last : at - 1,
    PageDown: at + 15,
    PageUp: at - 15,
    Home: 0,
    End: last,
  };
  const target = targets[key];
  return target === undefined ? null : (rows[Math.max(0, Math.min(last, target))] ?? null);
}
