import { useVirtualizer } from '@tanstack/react-virtual';
import {
  type DragEvent,
  type KeyboardEvent,
  type MouseEvent,
  useCallback,
  useEffect,
  useMemo,
  useRef,
} from 'react';
import { t } from '@/i18n';
import { useSends } from '@/state/send';
import { useSettings } from '@/state/settings';
import { useTabs } from '@/state/tabs';
import { Button } from '@/ui/Button';
import { ContextMenu, type MenuEntry } from '@/ui/Menu';
import { useToday } from '../parts/days';
import { HISTORY_DRAG } from '../parts/history';
import { entriesOf, removeSends } from './actions';
import { EntryRow } from './EntryRow';
import { EVERYTHING, type Feed, readMore, refreshFeed } from './feeds';
import styles from './HistoryList.module.css';
import { menuFor } from './menu';
import { openEntry } from './open';
import { heightOf, keyOf, rowsOf } from './rows';
import { extendTo, select, toggle, useHistoryView } from './view';

/** Còn chừng này dòng nữa là hết thì tải tiếp, để người cuộn nhanh không phải đợi. */
const AHEAD = 60;

const idAt = (target: EventTarget | null) => {
  const found = target instanceof Element ? target.closest<HTMLElement>('[data-id]') : null;
  return found ? Number(found.dataset.id) : null;
};

const isPreviewing = () => useSettings.getState().previewTabs;

export function HistoryList({ feed }: { feed: Feed }) {
  const { entries, problem } = feed;
  const { selected, cursor } = useHistoryView();
  const now = useToday();
  const rows = useMemo(() => rowsOf(entries, now), [entries, now]);
  const box = useRef<HTMLDivElement>(null);
  const active = useTabs((state) => (state.active?.type === 'item' ? state.active.id : null));
  const shown = useSends((state) => (active ? state.reports[active]?.history : null));

  const list = useVirtualizer({
    count: rows.length,
    getScrollElement: () => box.current,
    estimateSize: (index) => heightOf(rows[index]),
    overscan: 10,
    getItemKey: useCallback((index: number) => rows[index]?.key ?? index, [rows]),
    // Có dòng mới ở trên thì giữ nguyên chỗ đang đọc. Đang ở đầu danh sách thì để dòng mới hiện ra.
    anchorTo: box.current?.scrollTop ? 'end' : 'start',
  });
  const { filter } = feed;
  // biome-ignore lint/correctness/useExhaustiveDependencies: lọc theo cách khác thì xem lại từ đầu
  useEffect(() => list.scrollToOffset(0), [filter]);
  const items = list.getVirtualItems();
  const end = items.at(-1)?.index ?? 0;
  useEffect(() => {
    if (!problem && end >= rows.length - AHEAD) void readMore(EVERYTHING);
  }, [end, rows, problem]);

  const reveal = (id: number) => {
    const index = rows.findIndex((row) => row.key === keyOf(id));
    if (index >= 0) list.scrollToIndex(index);
  };
  const at = entries.findIndex(({ id }) => id === cursor);
  const chosen = (id = cursor) =>
    id !== null && !selected.has(id) ? entriesOf([id]) : entriesOf(selected);

  const click = (event: MouseEvent) => {
    const id = idAt(event.target);
    const entry = entries.find((entry) => entry.id === id);
    if (!entry) return;
    if (event.metaKey || event.ctrlKey) return toggle(entry.id);
    if (event.shiftKey) return extendTo(entry.id, entries);
    select([entry.id]);
    void openEntry(entry, { preview: isPreviewing() });
  };
  const step = (by: number, extend: boolean) => {
    const next = entries[Math.max(0, Math.min(entries.length - 1, at + by))];
    if (!next) return;
    if (extend) extendTo(next.id, entries);
    else select([next.id]);
    reveal(next.id);
  };
  const press = (event: KeyboardEvent) => {
    if (event.nativeEvent.isComposing || event.target !== event.currentTarget || event.altKey) {
      return;
    }
    const entry = entries[at];
    const { shiftKey } = event;
    const remove = () => removeSends(chosen().map(({ id }) => id));
    const keys: Record<string, () => unknown> =
      event.metaKey || event.ctrlKey
        ? {
            a: () => useHistoryView.setState({ selected: new Set(entries.map(({ id }) => id)) }),
            Backspace: remove,
          }
        : {
            ArrowDown: () => step(1, shiftKey),
            ArrowUp: () => step(-1, shiftKey),
            PageDown: () => step(10, shiftKey),
            PageUp: () => step(-10, shiftKey),
            Home: () => step(-entries.length, shiftKey),
            End: () => step(entries.length, shiftKey),
            Enter: () => entry && openEntry(entry),
            ' ': () => entry && openEntry(entry, { preview: isPreviewing() }),
            Escape: () => select(cursor === null ? [] : [cursor]),
            Delete: remove,
          };
    const action = keys[event.key];
    if (!action) return;
    event.preventDefault();
    event.stopPropagation();
    void action();
  };
  const startDrag = (event: DragEvent) => {
    const id = idAt(event.target);
    if (id === null) return;
    const dragged = chosen(id);
    if (!selected.has(id)) select([id]);
    event.dataTransfer.effectAllowed = 'copy';
    event.dataTransfer.setData(HISTORY_DRAG, JSON.stringify(dragged.map((entry) => entry.id)));
    event.dataTransfer.setData('text/plain', dragged.map(({ url }) => url).join('\n'));
  };
  const menu = (target: Element): MenuEntry[] => {
    const id = idAt(target);
    if (id === null) return [];
    if (!selected.has(id)) select([id]);
    return menuFor(chosen(id));
  };

  return (
    <>
      <ContextMenu items={menu}>
        <div
          ref={box}
          role="listbox"
          tabIndex={0}
          aria-label={t('Các lần gửi')}
          aria-multiselectable
          aria-activedescendant={at >= 0 && cursor !== null ? keyOf(cursor) : undefined}
          className={styles.list}
          onClick={click}
          onDoubleClick={(event) => {
            const id = idAt(event.target);
            const entry = entries.find((entry) => entry.id === id);
            if (entry) void openEntry(entry);
          }}
          onKeyDown={press}
          onDragStart={startDrag}
        >
          <div role="presentation" className={styles.space} style={{ height: list.getTotalSize() }}>
            {items.map(({ index, key, start }) => {
              const row = rows[index];
              if (!row) return null;
              if (!row.entry) {
                const style = { transform: `translateY(${start}px)` };
                return (
                  <div key={key} role="presentation" className={styles.day} style={style}>
                    {row.title}
                  </div>
                );
              }
              const { entry } = row;
              return (
                <EntryRow
                  key={key}
                  entry={entry}
                  top={start}
                  selected={selected.has(entry.id)}
                  current={entry.id === shown}
                />
              );
            })}
          </div>
        </div>
      </ContextMenu>
      {problem && (
        <div role="alert" className={styles.failed}>
          <span>{t('Chưa tải được lịch sử: {problem}', { problem })}</span>
          <Button size="sm" onClick={() => void refreshFeed(EVERYTHING)}>
            {t('Thử lại')}
          </Button>
        </div>
      )}
    </>
  );
}
