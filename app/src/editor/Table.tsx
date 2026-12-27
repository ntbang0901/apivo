import clsx from 'clsx';
import { GripVertical, Trash2 } from 'lucide-react';
import {
  createContext,
  type KeyboardEvent,
  type PointerEvent,
  type ReactNode,
  use,
  useRef,
} from 'react';
import { t } from '@/i18n';
import { IconButton } from '@/ui/Button';
import { Checkbox } from '@/ui/Toggle';
import { useColumns } from './columns';
import { useReorder } from './reorder';
import styles from './Table.module.css';

interface TableProps {
  label: string;
  /** Tên cột; cột cần tiêu đề không chỉ là chữ thì ghi kèm khóa. */
  columns: (string | { key: string; head: ReactNode })[];
  /** Có thì kéo đổi chỗ được các dòng. */
  onMove?: ((from: number, to: number) => void) | undefined;
  children: ReactNode;
}

type Reorder = ReturnType<typeof useReorder>;
const ReorderContext = createContext<Reorder | null>(null);

const NARROWEST = 0.35;

/** Khung chung của mọi bảng sửa được: tiêu đề cột kéo giãn được, dòng kéo đổi chỗ được. */
export function Table({ label, columns, onMove, children }: TableProps) {
  const { widths: saved, setWidths, style } = useColumns(columns.length);
  const reorder = useReorder((from, to) => onMove?.(from, to));
  const head = useRef<HTMLDivElement>(null);
  const start = useRef<{ x: number; widths: number[]; unit: number } | null>(null);

  const grab = (event: PointerEvent<HTMLElement>, index: number) => {
    event.currentTarget.setPointerCapture(event.pointerId);
    const cell = head.current?.children[index]?.getBoundingClientRect();
    if (cell)
      start.current = { x: event.clientX, widths: saved, unit: cell.width / (saved[index] ?? 1) };
  };
  const drag = (event: PointerEvent, index: number) => {
    if (!start.current) return;
    const { x, widths, unit } = start.current;
    const [left = 1, right = 1] = widths.slice(index, index + 2);
    const wanted = (event.clientX - x) / unit;
    const moved = Math.max(NARROWEST - left, Math.min(wanted, right - NARROWEST));
    setWidths(widths.toSpliced(index, 2, left + moved, right - moved));
  };

  return (
    <ReorderContext value={onMove ? reorder : null}>
      <div
        role="table"
        aria-label={label}
        data-rows
        className={styles.table}
        style={style}
        onKeyDown={moveFocus}
      >
        <div role="rowgroup" className={styles.group}>
          <div role="row" className={clsx(styles.row, styles.head)}>
            <span />
            <div ref={head} className={styles.cells}>
              {columns.map((column, index) => (
                <span
                  key={typeof column === 'string' ? column : column.key}
                  role="columnheader"
                  className={styles.column}
                >
                  {typeof column === 'string' ? column : column.head}
                  {index < columns.length - 1 && (
                    <span
                      className={styles.resizer}
                      onPointerDown={(event) => grab(event, index)}
                      onPointerMove={(event) => drag(event, index)}
                      onPointerUp={() => {
                        start.current = null;
                      }}
                    />
                  )}
                </span>
              ))}
            </div>
            <span />
          </div>
        </div>
        <div role="rowgroup" className={styles.group}>
          {children}
        </div>
      </div>
    </ReorderContext>
  );
}

/** Mũi tên lên xuống đi sang dòng bên cạnh, cùng cột. */
function moveFocus(event: KeyboardEvent<HTMLElement>): void {
  const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
  const { target } = event;
  if (!step || event.defaultPrevented || event.nativeEvent.isComposing) return;
  if (!(target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement)) return;
  if (target.type === 'checkbox' || target.value.includes('\n')) return;
  const row = target.closest('[data-row]');
  const fields = (one: Element | null | undefined) => [
    ...(one?.querySelectorAll<HTMLElement>('textarea, input:not([type="checkbox"])') ?? []),
  ];
  const column = fields(row).indexOf(target);
  const rows = [...event.currentTarget.querySelectorAll('[data-row]')];
  const next = fields(rows[rows.indexOf(row as Element) + step])[column];
  if (!next) return;
  event.preventDefault();
  next.focus();
}

interface RowProps {
  index: number;
  /** Dòng trống ở cuối bảng. */
  extra?: boolean;
  /** Tên của dòng, để đọc cho người dùng trình đọc màn hình. */
  name: string;
  /** Thiếu thì dòng không tắt được. */
  enabled?: boolean | undefined;
  onToggle?: (enabled: boolean) => void;
  onRemove?: (() => void) | undefined;
  /** Nút thêm ở cuối dòng. */
  actions?: ReactNode;
  children: ReactNode;
}

export function TableRow({
  index,
  extra = false,
  name,
  enabled,
  onToggle,
  onRemove,
  actions,
  children,
}: RowProps) {
  const reorder = use(ReorderContext);
  const what = name || t('dòng {row}', { row: index + 1 });
  return (
    <div
      role="row"
      data-row={extra ? undefined : index}
      data-drop={reorder?.dropMark(index)}
      className={clsx(styles.row, reorder?.dragging === index && styles.dragging)}
    >
      <span role="cell" className={styles.lead}>
        {reorder && !extra && (
          <span className={styles.grip} {...reorder.handleProps(index)}>
            <GripVertical size={13} aria-hidden />
          </span>
        )}
        {enabled !== undefined && !extra && (
          <Checkbox
            checked={enabled}
            onChange={(next) => onToggle?.(next)}
            label={enabled ? t('Tắt {name}', { name: what }) : t('Bật {name}', { name: what })}
            hideLabel
          />
        )}
      </span>
      <div className={styles.cells}>{children}</div>
      <span role="cell" className={styles.actions}>
        {!extra && actions}
        {!extra && onRemove && (
          <IconButton
            label={t('Xóa {name}', { name: what })}
            icon={Trash2}
            size="sm"
            onClick={onRemove}
          />
        )}
      </span>
    </div>
  );
}

export function Cell({ children, className }: { children: ReactNode; className?: string }) {
  return (
    <div role="cell" className={clsx(styles.cell, className)}>
      {children}
    </div>
  );
}
