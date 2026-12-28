import { ContextMenu as BaseContextMenu } from '@base-ui/react/context-menu';
import { Menu as Base } from '@base-ui/react/menu';
import clsx from 'clsx';
import { Check, ChevronRight, type LucideIcon } from 'lucide-react';
import {
  type FocusEvent,
  type KeyboardEvent,
  type MouseEvent,
  type ReactElement,
  type ReactNode,
  useCallback,
  useRef,
  useState,
} from 'react';
import { score } from '@/search/match';
import { Kbd } from './Kbd';
import styles from './Menu.module.css';

export interface MenuAction {
  label: string;
  /** Những từ khác cũng tìm ra mục này. */
  keywords?: string | undefined;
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

/** Ô tìm ở đầu menu. */
interface Search {
  placeholder: string;
  /** Hiện khi không tìm thấy gì. */
  nothing: string;
}

interface MenuProps {
  /** Hàm được gọi mỗi lần mở, để danh sách luôn mới. */
  items: MenuEntry[] | (() => MenuEntry[]);
  /** Nút mở menu. */
  children: ReactElement;
  search?: Search;
  align?: Align;
  side?: 'top' | 'bottom' | 'left' | 'right';
  /** Chỉ cần khi có nơi khác cũng mở được menu này, ví dụ một phím tắt. */
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
}

export function Menu({
  items,
  children,
  search,
  align = 'start',
  side = 'bottom',
  ...control
}: MenuProps) {
  return (
    <Base.Root {...control}>
      <Base.Trigger render={children as ReactElement<Record<string, unknown>>} />
      <Base.Portal>
        <Base.Positioner className={styles.positioner} sideOffset={4} align={align} side={side}>
          <Popup items={items} search={search} />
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
  search?: Search;
  /** Chỗ vừa bấm chuột phải. */
  at: Point;
  onClose: () => void;
}

/**
 * Menu mở sẵn ở một chỗ, cho nơi chỉ thỉnh thoảng mới thay menu của hệ điều hành. `ContextMenu` thì
 * luôn chặn menu đó, kể cả khi không có mục nào để hiện.
 */
export function MenuAt({ items, search, at, onClose }: MenuAtProps) {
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
          <Popup items={items} search={search} />
        </Base.Positioner>
      </Base.Portal>
    </Base.Root>
  );
}

interface PopupProps {
  items: MenuEntry[] | (() => MenuEntry[]);
  search?: Search | undefined;
}

function Popup({ items, search }: PopupProps) {
  const entries = typeof items === 'function' ? items() : items;
  if (search) return <Searchable items={entries} search={search} />;
  return (
    <Base.Popup className={styles.popup}>
      <Entries items={entries} />
    </Base.Popup>
  );
}

/** Các mục khớp, mục khớp hơn đứng trước. Mục trong menu con hiện thẳng ra. */
function matching(items: MenuEntry[], query: string): MenuEntry[] {
  const actions = items.flatMap((entry) => {
    if (!entry || entry === '-' || 'heading' in entry) return [];
    return 'items' in entry ? (matching(entry.items, '') as MenuAction[]) : [entry];
  });
  if (!query) return actions;
  return actions
    .map((action) => ({ action, points: score(query, action.label, action.keywords) }))
    .filter(({ points }) => points > 0)
    .toSorted((a, b) => b.points - a.points)
    .map(({ action }) => action);
}

/** Con trỏ gõ ở ô tìm từ lúc mở; mũi tên đi vào danh sách, gõ tiếp thì quay lại ô tìm. */
function Searchable({ items, search }: { items: MenuEntry[]; search: Search }) {
  const [query, setQuery] = useState('');
  const box = useRef<HTMLInputElement>(null);
  const wanted = query.trim();
  const shown = wanted ? matching(items, wanted) : items;
  const isSettled = useRef(false);
  const isEscaping = useRef(false);
  const settle = () => {
    isSettled.current = true;
    isEscaping.current = false;
  };
  // Phím tắt mở menu bằng cách bấm hộ nút, nên thư viện tưởng chỗ cũ là nút đó.
  const [before] = useState(() => document.activeElement);
  const returnTo = () => {
    const now = document.activeElement;
    const hadPlace = before instanceof HTMLElement && before !== document.body;
    if (isEscaping.current && hadPlace && before.isConnected) return before;
    // Mục vừa chọn đã đưa con trỏ tới chỗ mới thì để yên ở đó.
    return !now || now === document.body || now.closest('[role=menu]') !== null;
  };
  // Mở bằng phím thì thư viện đưa con trỏ tới mục đầu, sau khi ô tìm đã nhận nó.
  const keepInBox = (event: FocusEvent) => {
    if (!isSettled.current && event.target !== box.current) box.current?.focus();
  };
  const keys = (event: KeyboardEvent<HTMLElement>) => {
    settle();
    const { key, nativeEvent } = event;
    isEscaping.current = key === 'Escape';
    const isText = key.length === 1 && !event.metaKey && !event.ctrlKey && !event.altKey;
    if (event.target !== box.current) {
      // Menu hiểu chữ gõ là nhảy tới mục bắt đầu bằng chữ đó; ở đây gõ là tìm tiếp.
      if ((isText && key !== ' ') || key === 'Backspace') {
        box.current?.focus();
        event.stopPropagation();
      }
      return;
    }
    if (key === 'Escape' || key === 'Tab') return;
    event.stopPropagation();
    if (nativeEvent.isComposing) return;
    // Mục đầu đã sáng sẵn, nên mũi tên xuống đi tới mục thứ hai.
    const found = [...event.currentTarget.querySelectorAll<HTMLElement>('[role=menuitem]')];
    const next = key === 'ArrowDown' ? (found[1] ?? found[0]) : key === 'ArrowUp' && found.at(-1);
    if (next) next.focus();
    else if (key === 'Enter') found[0]?.click();
    if (next || key === 'Enter') event.preventDefault();
  };
  return (
    <Base.Popup
      className={clsx(styles.popup, styles.searchable)}
      onKeyDownCapture={keys}
      onFocusCapture={keepInBox}
      onPointerMoveCapture={settle}
      finalFocus={returnTo}
    >
      <input
        ref={box}
        // biome-ignore lint/a11y/noAutofocus: mở menu này là để gõ tìm
        autoFocus
        type="text"
        className={styles.search}
        placeholder={search.placeholder}
        aria-label={search.placeholder}
        spellCheck={false}
        autoComplete="off"
        value={query}
        onChange={(event) => setQuery(event.target.value)}
      />
      <div className={styles.found}>
        <Entries items={shown} />
        {shown.length === 0 && <div className={styles.nothing}>{search.nothing}</div>}
      </div>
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
