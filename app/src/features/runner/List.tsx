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
/** Khoảng hở trên dòng đầu và dưới dòng cuối. Đặt bằng CSS thì chỗ cuộn tới bị lệch đúng chừng này. */
const PADDING = 4;

interface Props<T> extends Omit<ComponentProps<'div'>, 'children' | 'onKeyDown'> {
  label: string;
  rows: T[];
  keyOf: (row: T) => string;
  /** Dòng con trỏ bàn phím đang đứng. Đổi thì danh sách cuộn tới đó. */
  cursor: string | null;
  /** Tên dòng cho trình đọc màn hình, và nó có đang được chọn không. */
  describe: (row: T) => { label: string; selected?: boolean; className?: string | undefined };
  children: (row: T) => ReactNode;
  height?: number;
  many?: boolean;
  /** Tên để hẹn đưa con trỏ bàn phím vào đây. */
  aim?: string;
  /** `false` khi phím này không phải của danh sách. */
  onKey: (key: string, event: KeyboardEvent) => boolean;
  onPick: (row: T, event: { metaKey: boolean; shiftKey: boolean }) => void;
  onOpen?: (row: T) => void;
  menu?: (row: T) => MenuEntry[];
  /** Thuộc tính thêm cho từng dòng, ví dụ để kéo thả. */
  rowProps?: (row: T) => ComponentProps<'div'>;
}

/** Danh sách chỉ vẽ những dòng đang thấy. Cả danh sách là một điểm dừng của phím Tab. */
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
  // Chỉ cuộn khi con trỏ đổi chỗ, không phải mỗi khi có dòng mới chen vào.
  // biome-ignore lint/correctness/useExhaustiveDependencies: như trên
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
        // Ô chọn trong dòng tự làm việc của nó.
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
            // biome-ignore lint/a11y/useFocusableInteractive: danh sách giữ focus và báo dòng hiện tại bằng aria-activedescendant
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

/** Dòng mà các phím mũi tên, trang, đầu và cuối đưa tới. `null` khi phím không để di chuyển. */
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
