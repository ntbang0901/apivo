import { useVirtualizer } from '@tanstack/react-virtual';
import {
  type DragEvent,
  type KeyboardEvent,
  type MouseEvent,
  useEffect,
  useRef,
  useState,
} from 'react';
import type { Spot } from '@/engine/api';
import { HISTORY_DRAG, saveSends } from '@/features/parts/history';
import { removeItems } from '@/features/parts/items';
import { t } from '@/i18n';
import { useSettings } from '@/state/settings';
import { openItem, useTabs } from '@/state/tabs';
import { nodeOf, useTree } from '@/state/tree';
import { ContextMenu, type MenuEntry } from '@/ui/Menu';
import { addRequest, copyInto, copyItems, duplicate, move, paste } from './actions';
import { menuFor } from './menu';
import { type DropSide, dropSpot, type Row, visibleRows } from './rows';
import styles from './Tree.module.css';
import { TreeRow } from './TreeRow';
import { select, setOpen, useOpenItems, useTreeView } from './view';

const ROW = 28;
const DRAG = 'application/x-s1post-items';
/** Giữ chuột trên một thư mục đóng chừng này thì nó tự mở, để thả sâu hơn. */
const OPEN_DELAY = 650;

interface Drop {
  key: string;
  side: DropSide;
  spot: Spot;
}

const keyAt = (target: EventTarget | null) =>
  target instanceof Element ? target.closest<HTMLElement>('[data-key]')?.dataset.key : undefined;

export function Tree() {
  const roots = useTree((state) => state.collections);
  const nodes = useTree((state) => state.nodes);
  const { query, selected, cursor, renaming } = useTreeView();
  const open = useOpenItems();
  const active = useTabs(({ active }) => (active?.type === 'item' ? active.id : null));
  const rows = visibleRows(roots, nodes, (id) => open.has(id), query);
  const box = useRef<HTMLDivElement>(null);
  const [drop, setDrop] = useState<Drop | null>(null);
  const dragged = useRef<string[]>([]);
  const waiting = useRef<{ key: string; timer: ReturnType<typeof setTimeout> } | null>(null);

  const list = useVirtualizer({
    count: rows.length,
    getScrollElement: () => box.current,
    estimateSize: () => ROW,
    overscan: 12,
    getItemKey: (index) => rows[index]?.key ?? index,
  });
  const at = rows.findIndex((row) => row.key === cursor);
  useEffect(() => {
    if (at >= 0) list.scrollToIndex(at);
  }, [at, list]);

  const rowOf = (key: string | undefined) => rows.find((row) => row.key === key);
  const activate = (row: Row, preview: boolean) => {
    const { node } = row;
    if (row.empty) return void addRequest(node.id);
    if (node.kind !== 'request' && preview) return setOpen([node.id], !row.open);
    openItem(node.id, { preview: preview && useSettings.getState().previewTabs });
  };
  const click = (event: MouseEvent) => {
    const row = rowOf(keyAt(event.target));
    if (!row) return;
    if (event.metaKey || event.ctrlKey) {
      const others = selected.filter((key) => key !== row.key);
      select(others.length < selected.length ? others : [...selected, row.key], row.key);
    } else if (event.shiftKey && at >= 0) {
      const here = rows.indexOf(row);
      const range = rows.slice(Math.min(at, here), Math.max(at, here) + 1);
      useTreeView.setState({ selected: range.map(({ key }) => key) });
    } else {
      select([row.key]);
      const isChevron = (event.target as Element).closest('[data-chevron]');
      if (isChevron && row.open !== null) setOpen([row.node.id], !row.open);
      else activate(row, true);
    }
  };

  /** Các phần tử đang chọn. Mẫu của request không di chuyển riêng được. */
  const chosen = (key = cursor) => {
    const keys = key && !selected.includes(key) ? [key] : selected;
    return keys.filter((one) => nodeOf(one));
  };
  const step = (by: number) => {
    const next = rows[Math.max(0, Math.min(rows.length - 1, at + by))];
    if (next) select([next.key]);
  };
  const press = (event: KeyboardEvent) => {
    if (event.nativeEvent.isComposing || event.target !== event.currentTarget) return;
    const row = rows[at];
    const mod = event.metaKey || event.ctrlKey;
    const ids = chosen();
    const keys: Record<string, () => unknown> = mod
      ? {
          c: () => copyItems(ids),
          x: () => copyItems(ids, true),
          v: () => row && paste(row.node.id),
          d: () => duplicate(ids),
          Backspace: () => removeItems(ids),
        }
      : {
          ArrowDown: () => step(1),
          ArrowUp: () => step(-1),
          Home: () => step(-rows.length),
          End: () => step(rows.length),
          PageDown: () => step(12),
          PageUp: () => step(-12),
          ArrowRight: () => (row?.open === false ? setOpen([row.node.id], true) : step(1)),
          ArrowLeft: () => {
            if (row?.open && !query) return setOpen([row.node.id], false);
            const parent = row?.example ? row.node.id : row?.node.parent;
            if (parent) select([parent]);
          },
          Enter: () => row && activate(row, false),
          ' ': () => row && activate(row, true),
          F2: () => row && !row.example && useTreeView.setState({ renaming: row.node.id }),
          Delete: () => removeItems(ids),
        };
    const action = keys[event.key];
    if (!action || event.altKey) return;
    event.preventDefault();
    event.stopPropagation();
    void action();
  };

  const startDrag = (event: DragEvent) => {
    const row = rowOf(keyAt(event.target));
    if (!row || row.example || row.empty) return event.preventDefault();
    const ids = chosen(row.key);
    if (!selected.includes(row.key)) select([row.key]);
    dragged.current = ids;
    event.dataTransfer.effectAllowed = 'copyMove';
    event.dataTransfer.setData(DRAG, JSON.stringify(ids));
    event.dataTransfer.setData('text/plain', ids.map((id) => nodeOf(id)?.name).join('\n'));
  };
  const openLater = (row: Row | undefined) => {
    if (waiting.current?.key === row?.key) return;
    if (waiting.current) clearTimeout(waiting.current.timer);
    waiting.current =
      row?.open === false
        ? { key: row.key, timer: setTimeout(() => setOpen([row.node.id], true), OPEN_DELAY) }
        : null;
  };
  const dragOver = (event: DragEvent) => {
    const { types } = event.dataTransfer;
    const isHistory = types.includes(HISTORY_DRAG);
    if (!isHistory && !types.includes(DRAG)) return;
    const element = (event.target as Element).closest<HTMLElement>('[data-key]');
    const row = rowOf(element?.dataset.key);
    openLater(row);
    const next = element && row ? dropAt(element, row, event.clientY) : null;
    setDrop(next);
    if (!next) return;
    event.preventDefault();
    event.dataTransfer.dropEffect = isHistory || event.altKey ? 'copy' : 'move';
  };
  const dropAt = (element: HTMLElement, row: Row, y: number): Drop | null => {
    const { top, height } = element.getBoundingClientRect();
    const ratio = (y - top) / height;
    const isGroup = row.node.kind !== 'request' && !row.empty;
    const edge = ratio < 0.5 ? 'before' : 'after';
    const order: DropSide[] =
      isGroup && ratio > 0.25 && ratio < 0.75 ? ['inside', edge] : [edge, 'inside'];
    for (const side of order) {
      const spot = dropSpot(row, side, dragged.current, nodes, roots);
      if (spot) return { key: row.key, side, spot };
    }
    return null;
  };
  const endDrag = () => {
    openLater(undefined);
    setDrop(null);
    dragged.current = [];
  };
  const finish = (event: DragEvent) => {
    const { types } = event.dataTransfer;
    // File kéo từ ngoài vào là việc của cả cửa sổ.
    if (!types.includes(DRAG) && !types.includes(HISTORY_DRAG)) return;
    event.preventDefault();
    const ids = dragged.current;
    const sends = event.dataTransfer.getData(HISTORY_DRAG);
    if (drop && sends) void saveSends(JSON.parse(sends), drop.spot);
    else if (drop && ids.length)
      void (event.altKey ? copyInto(ids, drop.spot) : move(ids, drop.spot));
    endDrag();
  };

  const menu = (target: Element): MenuEntry[] => {
    const row = rowOf(keyAt(target));
    if (!row) return [];
    if (!selected.includes(row.key)) select([row.key]);
    return menuFor(chosen(row.key));
  };

  return (
    <ContextMenu items={menu}>
      <div
        ref={box}
        role="tree"
        tabIndex={0}
        aria-label="Collections"
        aria-multiselectable
        aria-activedescendant={at >= 0 ? `tree-${cursor}` : undefined}
        className={styles.tree}
        onClick={click}
        onDoubleClick={(event) => {
          const row = rowOf(keyAt(event.target));
          if (row && !row.empty) activate(row, false);
        }}
        onKeyDown={press}
        onDragStart={startDrag}
        onDragOver={dragOver}
        onDragLeave={(event) => {
          if (!event.currentTarget.contains(event.relatedTarget as Node | null)) setDrop(null);
        }}
        onDragEnd={endDrag}
        onDrop={finish}
      >
        <div className={styles.space} style={{ height: list.getTotalSize() }}>
          {list.getVirtualItems().map(({ index, key, start }) => {
            const row = rows[index];
            return (
              row && (
                <TreeRow
                  key={key}
                  row={row}
                  top={start}
                  selected={selected.includes(row.key)}
                  current={!row.example && row.node.id === active}
                  renaming={!row.example && !row.empty && renaming === row.node.id}
                  drop={drop?.key === row.key ? drop.side : null}
                  menu={menuFor}
                />
              )
            );
          })}
        </div>
        {!rows.length && query && <p className={styles.none}>{t('Không có gì khớp')}</p>}
      </div>
    </ContextMenu>
  );
}
