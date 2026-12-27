import { useVirtualizer } from '@tanstack/react-virtual';
import { type MouseEvent, useCallback, useEffect, useMemo, useRef } from 'react';
import { t } from '@/i18n';
import { useDrafts, useUnsaved } from '@/state/drafts';
import { EXAMPLE } from '@/state/examples';
import { useSettings } from '@/state/settings';
import { openExample, openItem, useTabs } from '@/state/tabs';
import { isItem, useTree } from '@/state/tree';
import { ContextMenu, type MenuEntry } from '@/ui/Menu';
import { addRequest } from './actions';
import { chosenFrom } from './chosen';
import { isFiltering } from './filter';
import { menuFor } from './menu';
import { type Row, visibleRows } from './rows';
import styles from './Tree.module.css';
import { TreeRow } from './TreeRow';
import { useTreeDrag } from './useTreeDrag';
import { useTreeKeys } from './useTreeKeys';
import { select, setOpen, useOpenItems, useRoots, useTreeView } from './view';

const ROW = 24;

function activate(row: Row, preview: boolean): void {
  const { type, node, example, open } = row;
  if (type === 'empty') return void addRequest(node.id);
  const opens = type === 'drafts' || (type === 'item' && !isItem(node.kind));
  if (type === 'drafts' || (opens && preview)) setOpen([node.id], !open);
  else {
    const options = { preview: preview && useSettings.getState().previewTabs };
    if (example) openExample(example.id, options);
    else openItem(node.id, options);
  }
}

export function Tree() {
  const nodes = useTree((state) => state.nodes);
  const { shown: roots, order } = useRoots();
  const drafts = useDrafts();
  const unsaved = useUnsaved();
  const { filter, selected, cursor, renaming } = useTreeView();
  const open = useOpenItems();
  const active = useTabs((state) => state.active);
  const { starred } = order;
  const rows = useMemo(
    () =>
      visibleRows({
        roots,
        nodes,
        drafts,
        isOpen: (id) => open.has(id),
        filter,
        unsaved,
        starred,
      }),
    [roots, nodes, drafts, open, filter, unsaved, starred],
  );
  const box = useRef<HTMLDivElement>(null);
  const list = useVirtualizer({
    count: rows.length,
    getScrollElement: () => box.current,
    estimateSize: () => ROW,
    overscan: 12,
    getItemKey: (index) => rows[index]?.key ?? index,
  });
  const byKey = useMemo(() => new Map(rows.map((row, index) => [row.key, index])), [rows]);
  const at = byKey.get(cursor ?? '') ?? -1;
  // Chỉ cuộn khi người dùng đổi dòng: mở một thư mục phía trên cũng đẩy dòng này đi chỗ khác.
  const seen = useRef<string | null>(null);
  useEffect(() => {
    if (at < 0 || seen.current === cursor) return;
    seen.current = cursor;
    list.scrollToIndex(at);
  }, [at, cursor, list]);

  const rowAt = useCallback(
    (target: EventTarget | null) => {
      const element = target instanceof Element ? target.closest<HTMLElement>('[data-key]') : null;
      return rows[byKey.get(element?.dataset.key ?? '') ?? -1];
    },
    [rows, byKey],
  );
  const choose = (row: Row) => chosenFrom(rows, selected, row);

  const click = (event: MouseEvent) => {
    const row = rowAt(event.target);
    if (!row) return;
    if (event.metaKey || event.ctrlKey) {
      const others = selected.filter((key) => key !== row.key);
      select(others.length < selected.length ? others : [...selected, row.key], row.key);
    } else if (event.shiftKey && at >= 0) {
      const from = byKey.get(useTreeView.getState().anchor ?? '') ?? at;
      const here = rows.indexOf(row);
      const range = rows.slice(Math.min(from, here), Math.max(from, here) + 1);
      useTreeView.setState({ selected: range.map(({ key }) => key), cursor: row.key });
    } else {
      select([row.key]);
      const isChevron = (event.target as Element).closest('[data-chevron]');
      if (isChevron && row.open !== null) setOpen([row.node.id], !row.open);
      else activate(row, true);
    }
  };

  const press = useTreeKeys({
    rows,
    at,
    choose,
    activate,
    isFiltering: isFiltering(filter),
    nodes,
    order,
  });
  const { drop, dragging, handlers } = useTreeDrag({ rowAt, choose, nodes, order });

  const menu = (target: Element): MenuEntry[] => {
    const row = rowAt(target);
    if (!row) return [];
    if (!selected.includes(row.key)) select([row.key]);
    return menuFor(choose(row));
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
          const row = rowAt(event.target);
          if (row && row.type !== 'empty' && row.type !== 'drafts') activate(row, false);
        }}
        onKeyDown={press}
        {...handlers}
      >
        <div className={styles.space} style={{ height: list.getTotalSize() }}>
          {list.getVirtualItems().map(({ index, key, start }) => {
            const row = rows[index];
            if (!row) return null;
            const isActive = row.example
              ? active?.type === EXAMPLE && active.id === row.example.id
              : active?.type === 'item' && active.id === row.node.id;
            const isOwn = row.type !== 'empty' && row.type !== 'drafts';
            return (
              <TreeRow
                key={key}
                row={row}
                top={start}
                selected={selected.includes(row.key)}
                isCursor={cursor === row.key}
                current={isOwn && isActive}
                renaming={renaming === row.key}
                unsaved={row.type === 'item' && unsaved.has(row.node.id)}
                starred={row.type === 'item' && starred.has(row.node.id)}
                drop={drop?.key === row.key ? drop.side : null}
                dragging={dragging.includes(row.example?.id ?? row.node.id)}
                menu={(one) => menuFor(chosenFrom(rows, [], one))}
              />
            );
          })}
        </div>
        {!rows.length && isFiltering(filter) && (
          <p className={styles.none}>{t('Không có gì khớp')}</p>
        )}
      </div>
    </ContextMenu>
  );
}
