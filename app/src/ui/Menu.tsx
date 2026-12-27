import { ContextMenu as BaseContextMenu } from '@base-ui/react/context-menu';
import { Menu as Base } from '@base-ui/react/menu';
import { Check, ChevronRight, type LucideIcon } from 'lucide-react';
import {
  type KeyboardEvent,
  type MouseEvent,
  type ReactElement,
  type ReactNode,
  useCallback,
  useState,
} from 'react';
import { Kbd } from './Kbd';
import styles from './Menu.module.css';

export interface MenuAction {
  label: string;
  onSelect: () => void;
  icon?: LucideIcon | undefined;
  /** Phím tắt dạng `Mod+S`. */
  shortcut?: string | undefined;
  /** Chữ phụ bên phải. */
  hint?: ReactNode;
  checked?: boolean;
  /** Màu của biểu tượng, ví dụ màu của môi trường. */
  color?: string | undefined;
  danger?: boolean;
  disabled?: boolean;
  /** Bấm xong menu vẫn mở, để chọn được nhiều mục liền nhau. */
  stay?: boolean;
}

interface Submenu {
  label: string;
  icon?: LucideIcon;
  items: MenuEntry[];
}

interface Heading {
  heading: string;
  detail?: string | undefined;
}

/** Mục `false`, `null`, `undefined` bị bỏ qua, để viết điều kiện ngay trong danh sách. */
export type MenuEntry = MenuAction | Submenu | Heading | '-' | false | null | undefined;

type Align = 'start' | 'center' | 'end';

interface MenuProps {
  /** Hàm được gọi mỗi lần mở, để danh sách luôn mới. */
  items: MenuEntry[] | (() => MenuEntry[]);
  /** Nút mở menu. */
  children: ReactElement;
  align?: Align;
  side?: 'top' | 'bottom' | 'left' | 'right';
  /** Chỉ cần khi có nơi khác cũng mở được menu này, ví dụ một phím tắt. */
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
}

export function Menu({ items, children, align = 'start', side = 'bottom', ...control }: MenuProps) {
  return (
    <Base.Root {...control}>
      <Base.Trigger render={children as ReactElement<Record<string, unknown>>} />
      <Base.Portal>
        <Base.Positioner className={styles.positioner} sideOffset={4} align={align} side={side}>
          <Popup items={items} />
        </Base.Positioner>
      </Base.Portal>
    </Base.Root>
  );
}

interface ContextMenuProps {
  /** Nhận phần tử bị bấm, để một menu dùng chung cho cả danh sách dài. */
  items: (target: Element) => MenuEntry[];
  children: ReactElement;
}

/** Mở menu chuột phải của một phần tử, như khi bấm chuột vào nó. */
export function openContextMenu(target: Element | null): void {
  if (!target) return;
  const { left, bottom, width } = target.getBoundingClientRect();
  const place = { clientX: left + Math.min(40, width / 2), clientY: bottom };
  target.dispatchEvent(
    new window.MouseEvent('contextmenu', { bubbles: true, cancelable: true, ...place }),
  );
}

/** WebKit trên macOS không tự mở menu chuột phải bằng phím nào cả. */
function openByKey(event: KeyboardEvent): void {
  // Menu nằm trong menu khác thì chỉ mở một lần.
  if (event.key !== 'F10' || !event.shiftKey || event.defaultPrevented) return;
  event.preventDefault();
  openContextMenu(event.target as Element);
}

export function ContextMenu({ items, children }: ContextMenuProps) {
  const [entries, setEntries] = useState<MenuEntry[]>([]);
  const prepare = useCallback(
    (event: MouseEvent) => setEntries(items(event.target as Element)),
    [items],
  );
  const shown = entries.some(Boolean);
  return (
    <BaseContextMenu.Root>
      <BaseContextMenu.Trigger
        render={children as ReactElement<Record<string, unknown>>}
        onContextMenu={prepare}
        onKeyDown={openByKey}
      />
      {shown && (
        <Base.Portal>
          <Base.Positioner className={styles.positioner}>
            <Popup items={entries} />
          </Base.Positioner>
        </Base.Portal>
      )}
    </BaseContextMenu.Root>
  );
}

export interface Point {
  x: number;
  y: number;
}

interface MenuAtProps {
  items: MenuEntry[];
  /** Chỗ vừa bấm chuột phải. */
  at: Point;
  onClose: () => void;
}

/**
 * Menu mở sẵn ở một chỗ, cho nơi chỉ thỉnh thoảng mới thay menu của hệ điều hành. `ContextMenu` thì
 * luôn chặn menu đó, kể cả khi không có mục nào để hiện.
 */
export function MenuAt({ items, at, onClose }: MenuAtProps) {
  const anchor = { getBoundingClientRect: () => new DOMRect(at.x, at.y, 0, 0) };
  return (
    <Base.Root open onOpenChange={(open) => !open && onClose()}>
      <Base.Portal>
        <Base.Positioner
          className={styles.positioner}
          anchor={anchor}
          align="start"
          side="bottom"
          sideOffset={2}
        >
          <Popup items={items} />
        </Base.Positioner>
      </Base.Portal>
    </Base.Root>
  );
}

function Popup({ items }: { items: MenuEntry[] | (() => MenuEntry[]) }) {
  return (
    <Base.Popup className={styles.popup}>
      <Entries items={typeof items === 'function' ? items() : items} />
    </Base.Popup>
  );
}

function Entries({ items }: { items: MenuEntry[] }) {
  return items.map((entry, index) => {
    if (!entry) return null;
    // Danh sách dựng lại cả cụm mỗi lần mở nên thứ tự là đủ để phân biệt.
    const key = `${index}`;
    if (entry === '-') return <Base.Separator key={key} className={styles.separator} />;
    if ('heading' in entry) {
      return (
        <div key={key} className={styles.heading}>
          {entry.heading}
          {entry.detail && <div className={styles.detail}>{entry.detail}</div>}
        </div>
      );
    }
    if ('items' in entry) return <SubmenuEntry key={key} {...entry} />;
    return <ActionEntry key={key} {...entry} />;
  });
}

function ActionEntry({
  label,
  icon,
  shortcut,
  hint,
  checked,
  color,
  danger,
  disabled,
  stay = false,
  onSelect,
}: MenuAction) {
  return (
    <Base.Item
      className={styles.item}
      data-danger={danger || undefined}
      data-checked={checked || undefined}
      disabled={disabled}
      closeOnClick={!stay}
      onClick={onSelect}
    >
      <Lead icon={checked ? Check : icon} color={color} />
      <span className={styles.label}>{label}</span>
      {checked !== undefined && <span className="sr-only">{checked ? '✓' : ''}</span>}
      {hint !== undefined && <span className={styles.hint}>{hint}</span>}
      {shortcut && <Kbd keys={shortcut} />}
    </Base.Item>
  );
}

function SubmenuEntry({ label, icon, items }: Submenu) {
  return (
    <Base.SubmenuRoot>
      <Base.SubmenuTrigger className={styles.item}>
        <Lead icon={icon} />
        <span className={styles.label}>{label}</span>
        <ChevronRight size={14} aria-hidden />
      </Base.SubmenuTrigger>
      <Base.Portal>
        <Base.Positioner className={styles.positioner} sideOffset={2} alignOffset={-5}>
          <Popup items={items} />
        </Base.Positioner>
      </Base.Portal>
    </Base.SubmenuRoot>
  );
}

function Lead({
  icon: Icon,
  color,
}: {
  icon?: LucideIcon | undefined;
  color?: string | undefined;
}) {
  return (
    <span className={styles.lead} style={color ? { color } : undefined}>
      {Icon && <Icon size={14} aria-hidden />}
    </span>
  );
}
