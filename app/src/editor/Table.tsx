import clsx from 'clsx';
import { GripVertical, Trash2 } from 'lucide-react';
import {
  createContext,
  type KeyboardEvent,
  type PointerEvent,
  type ReactNode,
  type SyntheticEvent,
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
  /** Column names; a column whose heading is more than text also gives a key. */
  columns: (string | { key: string; head: ReactNode })[];
  /** When present, rows can be dragged to reorder. */
  onMove?: ((from: number, to: number) => void) | undefined;
  /** The header checkbox, for tables whose rows can be turned off. */
  all?: AllRows | undefined;
  children: ReactNode;
}

export interface AllRows {
  checked: boolean;
  /** Only some of the rows are on. */
  mixed: boolean;
  onToggle: (enabled: boolean) => void;
}

/** A button at the end of the heading row, placed by the table's container. */
export const HeadTool = createContext<ReactNode>(null);

type Reorder = ReturnType<typeof useReorder>;
const ReorderContext = createContext<Reorder | null>(null);

const NARROWEST = 0.35;
/** Each arrow press on a column divider changes it by this many pixels. */
const STEP = 16;

/** The shared frame of every editable table: resizable column headings, rows reordered by dragging. */
export function Table({ label, columns, onMove, all, children }: TableProps) {
  const { widths: saved, setWidths, style, reset } = useColumns(columns.length);
  const reorder = useReorder((from, to) => onMove?.(from, to));
  const tool = use(HeadTool);
  const head = useRef<HTMLDivElement>(null);
  const start = useRef<{ x: number; widths: number[]; unit: number } | null>(null);

  const unitOf = (index: number) => {
    const cell = head.current?.children[index]?.getBoundingClientRect();
    return cell ? cell.width / (saved[index] ?? 1) : 0;
  };
  /** Moves the divider between two columns by `wanted` units, based on the widths `widths`. */
  const shift = (index: number, wanted: number, widths = saved) => {
    const [left = 1, right = 1] = widths.slice(index, index + 2);
    const moved = Math.max(NARROWEST - left, Math.min(wanted, right - NARROWEST));
    setWidths(widths.toSpliced(index, 2, left + moved, right - moved));
  };
  const grab = (event: PointerEvent<HTMLElement>, index: number) => {
    event.currentTarget.setPointerCapture(event.pointerId);
    start.current = { x: event.clientX, widths: saved, unit: unitOf(index) };
  };
  const drag = (event: PointerEvent, index: number) => {
    if (!start.current?.unit) return;
    const { x, widths, unit } = start.current;
    shift(index, (event.clientX - x) / unit, widths);
  };
  const nudge = (event: KeyboardEvent, index: number) => {
    const way = { ArrowLeft: -STEP, ArrowRight: STEP }[event.key];
    if (!way) return;
    event.preventDefault();
    event.stopPropagation();
    const unit = unitOf(index);
    if (unit) shift(index, way / unit);
  };
  const nameOf = (column: (typeof columns)[number]) =>
    typeof column === 'string' ? column : column.key;

  /** Alt+arrow moves the current row. Caught before the input, which uses that key to open suggestions. */
  const moveRow = (event: KeyboardEvent<HTMLElement>) => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (!step || !event.altKey || !onMove || event.nativeEvent.isComposing) return;
    const target = event.target as HTMLElement;
    const from = Number(target.closest<HTMLElement>('[data-row]')?.dataset.row ?? Number.NaN);
    const count = event.currentTarget.querySelectorAll('[data-row]').length;
    if (Number.isNaN(from)) return;
    event.preventDefault();
    event.stopPropagation();
    if (from + step < 0 || from + step >= count) return;
    onMove(from, from + step);
    // Moving a row in the page makes the focused input lose the cursor.
    requestAnimationFrame(() => target.focus());
  };

  return (
    <ReorderContext value={onMove ? reorder : null}>
      <div
        role="table"
        aria-label={label}
        data-rows
        className={styles.table}
        style={style}
        onKeyDownCapture={moveRow}
        onKeyDown={moveFocus}
      >
        <div role="rowgroup" className={styles.group}>
          <div role="row" className={clsx(styles.row, styles.head)}>
            <span role={all ? 'columnheader' : undefined} className={styles.lead}>
              {all && (
                <Checkbox
                  checked={all.checked}
                  indeterminate={all.mixed}
                  onChange={() => all.onToggle(!all.checked)}
                  label={t('Use all rows')}
                  hideLabel
                />
              )}
            </span>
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
                      role="separator"
                      tabIndex={0}
                      aria-orientation="vertical"
                      aria-label={t('Width of column {name}', { name: nameOf(column) })}
                      aria-valuenow={Math.round((saved[index] ?? 1) * 100)}
                      className={styles.resizer}
                      onPointerDown={(event) => grab(event, index)}
                      onPointerMove={(event) => drag(event, index)}
                      onPointerUp={() => {
                        start.current = null;
                      }}
                      onDoubleClick={reset}
                      onKeyDown={(event) => nudge(event, index)}
                    />
                  )}
                </span>
              ))}
            </div>
            <span className={styles.tool}>{tool}</span>
          </div>
        </div>
        <div role="rowgroup" className={styles.group}>
          {children}
        </div>
      </div>
    </ReorderContext>
  );
}

type FieldElement = HTMLInputElement | HTMLTextAreaElement;

const fieldsIn = (row: Element | null | undefined): FieldElement[] => [
  ...(row?.querySelectorAll<FieldElement>('textarea, input:not([type="checkbox"])') ?? []),
];

/**
 * Up and down arrows go to the neighbouring row, same column. Enter moves on: name, value, then the next row.
 */
function moveFocus(event: KeyboardEvent<HTMLElement>): void {
  const { target, key } = event;
  const step = { ArrowDown: 1, ArrowUp: -1 }[key];
  if (event.nativeEvent.isComposing || event.altKey) return;
  if (!(target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement)) return;
  if (target.type === 'checkbox') return;
  const row = target.closest('[role="row"]');
  const rows = [...event.currentTarget.querySelectorAll('[role="row"]')];
  const at = rows.indexOf(row as Element);
  const column = fieldsIn(row).indexOf(target);
  let next: FieldElement | undefined;
  if (step) {
    if (event.defaultPrevented || target.value.includes('\n')) return;
    next = fieldsIn(rows[at + step])[column];
  } else if (key === 'Enter' && !event.metaKey && !event.ctrlKey && !event.shiftKey) {
    next = column === 0 ? fieldsIn(row)[1] : fieldsIn(rows[at + 1])[0];
  }
  if (!next) return;
  event.preventDefault();
  next.focus();
  if (!step) next.select();
}

interface RowProps {
  index: number;
  /** The blank row at the end of the table. */
  extra?: boolean;
  /** The row's name, read out to screen reader users. */
  name: string;
  /** Without it the row cannot be turned off. */
  enabled?: boolean | undefined;
  onToggle?: (enabled: boolean) => void;
  onRemove?: (() => void) | undefined;
  /** The add button at the end of the row. */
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
  const what = name || t('row {row}', { row: index + 1 });
  // In a cell with text this shortcut deletes text like any input; only an empty cell removes the whole row.
  const removeByKey = (event: KeyboardEvent<HTMLElement>) => {
    const { key, metaKey, ctrlKey } = event;
    if (key !== 'Backspace' || !(metaKey || ctrlKey) || extra || !onRemove) return;
    if ((event.target as FieldElement).value !== '') return;
    event.preventDefault();
    remove(event);
  };
  /** The cursor moves to the replacing row, otherwise it falls out of the table with the removed row. */
  const remove = ({ currentTarget, target }: SyntheticEvent<HTMLElement>) => {
    const table = currentTarget.closest('[role="table"]');
    const row = currentTarget.closest('[role="row"]');
    const column = Math.max(0, fieldsIn(row).indexOf(target as FieldElement));
    onRemove?.();
    requestAnimationFrame(() => {
      const rows = [...(table?.querySelectorAll('[role="row"]') ?? [])].slice(1);
      fieldsIn(rows[Math.min(index, rows.length - 1)])[column]?.focus();
    });
  };
  return (
    <div
      role="row"
      onKeyDown={removeByKey}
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
            label={
              enabled ? t('Turn off {name}', { name: what }) : t('Turn on {name}', { name: what })
            }
            hideLabel
          />
        )}
      </span>
      <div className={styles.cells}>{children}</div>
      <span role="cell" className={styles.actions}>
        {!extra && actions}
        {!extra && onRemove && (
          <IconButton
            label={t('Delete {name}', { name: what })}
            icon={Trash2}
            size="sm"
            onClick={remove}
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
