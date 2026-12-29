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
  /** Other words that also find this item. */
  keywords?: string | undefined;
  onSelect: () => void;
  icon?: LucideIcon | undefined;
  /** A shortcut like `Mod+S`. */
  shortcut?: string | undefined;
  /** Secondary text on the right. */
  hint?: ReactNode;
  checked?: boolean;
  /** The icon's color, for example an environment's color. */
  color?: string | undefined;
  danger?: boolean;
  disabled?: boolean;
  /** The menu stays open after clicking, to choose several in a row. */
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

/** `false`, `null` and `undefined` entries are skipped, so conditions can be written inline. */
export type MenuEntry = MenuAction | Submenu | Heading | '-' | false | null | undefined;

type Align = 'start' | 'center' | 'end';

/** A search box at the top of the menu. */
interface Search {
  placeholder: string;
  /** Shown when nothing is found. */
  nothing: string;
}

interface MenuProps {
  /** A function called on every opening, so the list is always fresh. */
  items: MenuEntry[] | (() => MenuEntry[]);
  /** The button opening the menu. */
  children: ReactElement;
  search?: Search;
  align?: Align;
  side?: 'top' | 'bottom' | 'left' | 'right';
  /** Only needed when something else can open this menu too, such as a shortcut. */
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
  /** Receives the clicked element, so one menu serves a whole long list. */
  items: (target: Element) => MenuEntry[];
  children: ReactElement;
}

/** Opens an element's context menu, as if it were right-clicked. */
export function openContextMenu(target: Element | null): void {
  if (!target) return;
  const { left, bottom, width } = target.getBoundingClientRect();
  const place = { clientX: left + Math.min(40, width / 2), clientY: bottom };
  target.dispatchEvent(
    new window.MouseEvent('contextmenu', { bubbles: true, cancelable: true, ...place }),
  );
}

/** WebKit on macOS opens no context menu by any key. */
function openByKey(event: KeyboardEvent): void {
  // A menu inside another menu opens only once.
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
  /** The spot just right-clicked. */
  at: Point;
  onClose: () => void;
}

/**
 * A menu opening at a place, for spots that only sometimes replace the system menu. `ContextMenu` always
 * blocks that menu, even with nothing to show.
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

/** Matching items, better matches first. Items of submenus are shown directly. */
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

/** The text cursor is in the search box from opening; arrows go into the list, typing returns to the box. */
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
  // A shortcut opens the menu by pressing the button for you, so the library thinks that button was the old
  // place.
  const [before] = useState(() => document.activeElement);
  const returnTo = () => {
    const now = document.activeElement;
    const hadPlace = before instanceof HTMLElement && before !== document.body;
    if (isEscaping.current && hadPlace && before.isConnected) return before;
    // The chosen item already moved focus somewhere new, so leave it there.
    return !now || now === document.body || now.closest('[role=menu]') !== null;
  };
  // Opened by key, the library moves focus to the first item after the search box already took it.
  const keepInBox = (event: FocusEvent) => {
    if (!isSettled.current && event.target !== box.current) box.current?.focus();
  };
  const keys = (event: KeyboardEvent<HTMLElement>) => {
    settle();
    const { key, nativeEvent } = event;
    isEscaping.current = key === 'Escape';
    const isText = key.length === 1 && !event.metaKey && !event.ctrlKey && !event.altKey;
    if (event.target !== box.current) {
      // A menu takes typed letters as jumping to the item starting with them; here typing keeps searching.
      if ((isText && key !== ' ') || key === 'Backspace') {
        box.current?.focus();
        event.stopPropagation();
      }
      return;
    }
    if (key === 'Escape' || key === 'Tab') return;
    event.stopPropagation();
    if (nativeEvent.isComposing) return;
    // The first item is already lit, so arrow down goes to the second.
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
        // biome-ignore lint/a11y/noAutofocus: opening this menu is for typing a search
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
    // The list is rebuilt as a whole on each opening, so position is enough to tell items apart.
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
