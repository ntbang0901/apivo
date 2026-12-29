import { useVirtualizer } from '@tanstack/react-virtual';
import { FolderInput, RotateCcw, Send, Trash2 } from 'lucide-react';
import { type KeyboardEvent, type MouseEvent, useEffect, useRef } from 'react';
import type { TrashItem } from '@/engine/api';
import { standsAlone } from '@/features/parts/items';
import { t } from '@/i18n';
import { ItemIcon } from '@/shell/ItemIcon';
import { ItemName } from '@/ui/ItemName';
import { ContextMenu, type MenuEntry, openContextMenu } from '@/ui/Menu';
import { purge, restore, restoreElsewhere } from './actions';
import { type Picked, type PickMode, pick } from './pick';
import styles from './TrashList.module.css';
import { formatDay, formatMoment, oldPlace, removedWhy, timeLeft } from './when';

const HEAD = 28;
const ROW = 44;
const PAGE = 8;

interface Props {
  items: TrashItem[];
  picked: Picked;
  onPick: (picked: Picked) => void;
  /** Takes keys as soon as it appears. */
  takesFocus: boolean;
}

/** Collections are top level and folders are not, so they cannot be restored to one place together. */
export const canGoTogether = (items: TrashItem[]): boolean =>
  new Set(items.map(({ kind }) => standsAlone(kind))).size === 1;

export function TrashList({ items, picked, onPick, takesFocus }: Props) {
  const box = useRef<HTMLDivElement>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: only when first shown; after that the cursor is the user's
  useEffect(() => {
    if (takesFocus) box.current?.focus();
  }, []);
  const list = useVirtualizer({
    count: items.length,
    getScrollElement: () => box.current,
    estimateSize: () => ROW,
    scrollMargin: HEAD,
    // The column heading row sticks on top, so do not scroll the selected row under it.
    scrollPaddingStart: HEAD,
    overscan: 8,
    getItemKey: (index) => items[index]?.id ?? index,
  });
  const order = items.map(({ id }) => id);
  const at = order.indexOf(picked.cursor ?? '');
  useEffect(() => {
    if (at >= 0) list.scrollToIndex(at);
  }, [at, list]);

  const itemAt = (target: EventTarget) =>
    items.find(
      ({ id }) => id === (target as Element).closest<HTMLElement>('[data-id]')?.dataset.id,
    );
  const chosen = items.filter(({ id }) => picked.ids.includes(id));
  const click = (event: MouseEvent) => {
    const item = itemAt(event.target);
    if (!item) return;
    const mode = event.metaKey || event.ctrlKey ? 'toggle' : event.shiftKey ? 'range' : 'one';
    onPick(pick(order, picked, item.id, mode));
  };
  const go = (by: number, mode: PickMode) => {
    const next = order[Math.max(0, Math.min(order.length - 1, at + by))];
    if (next) onPick(pick(order, picked, next, mode));
  };
  const press = (event: KeyboardEvent) => {
    if (event.nativeEvent.isComposing || event.altKey) return;
    const mode = event.shiftKey ? 'range' : 'one';
    const isMod = event.metaKey || event.ctrlKey;
    const openMenu = () => openContextMenu(document.getElementById(`trash-${picked.cursor}`));
    const actions: Record<string, () => unknown> = isMod
      ? {
          a: () => onPick({ ...picked, ids: order }),
          Backspace: () => purge(chosen),
        }
      : {
          ArrowDown: () => go(1, mode),
          ArrowUp: () => go(-1, mode),
          PageDown: () => go(PAGE, mode),
          PageUp: () => go(-PAGE, mode),
          Home: () => go(-order.length, mode),
          End: () => go(order.length, mode),
          Enter: () => restore(chosen),
          Delete: () => purge(chosen),
          ContextMenu: openMenu,
          ...(event.shiftKey && { F10: openMenu }),
        };
    const action = actions[event.key];
    if (!action) return;
    event.preventDefault();
    event.stopPropagation();
    void action();
  };
  const menu = (target: Element): MenuEntry[] => {
    const item = itemAt(target);
    if (!item) return [];
    const isInside = picked.ids.includes(item.id);
    if (!isInside) onPick(pick(order, picked, item.id, 'one'));
    const those = isInside ? chosen : [item];
    return [
      { label: t('Restore'), icon: RotateCcw, onSelect: () => void restore(those) },
      canGoTogether(those) && {
        label: t('Restore elsewhere…'),
        icon: FolderInput,
        onSelect: () => void restoreElsewhere(those),
      },
      '-',
      {
        label: t('Delete forever…'),
        icon: Trash2,
        danger: true,
        onSelect: () => void purge(those),
      },
    ];
  };

  return (
    <ContextMenu items={menu}>
      <div
        ref={box}
        role="listbox"
        tabIndex={0}
        aria-label={t('Trash')}
        aria-multiselectable
        aria-activedescendant={at >= 0 ? `trash-${picked.cursor}` : undefined}
        className={styles.list}
        onClick={click}
        onKeyDown={press}
      >
        <div className={styles.head} style={{ height: HEAD }} aria-hidden>
          <span>{t('Name and old place')}</span>
          <span>{t('Deleted')}</span>
          <span>{t('Deleted permanently')}</span>
        </div>
        <div className={styles.space} style={{ height: list.getTotalSize() }}>
          {list.getVirtualItems().map(({ index, key, start }) => {
            const item = items[index];
            return (
              item && (
                // biome-ignore lint/a11y/useFocusableInteractive: the list holds focus and reports the current row with aria-activedescendant
                <div
                  key={key}
                  id={`trash-${item.id}`}
                  data-id={item.id}
                  role="option"
                  aria-selected={picked.ids.includes(item.id)}
                  className={styles.row}
                  style={{ transform: `translateY(${start - HEAD}px)` }}
                >
                  <TrashRow item={item} />
                </div>
              )
            );
          })}
        </div>
      </div>
    </ContextMenu>
  );
}

export function TrashIcon({ item }: { item: TrashItem }) {
  // Older app versions did not record the method on deletion, and guessing GET can be wrong.
  if (item.kind === 'request' && !item.method) return <Send size={14} aria-label="Request" />;
  return <ItemIcon node={{ ...item, color: null }} />;
}

function TrashRow({ item }: { item: TrashItem }) {
  const place = [removedWhy(item), oldPlace(item)].filter(Boolean).join(' · ');
  return (
    <>
      <span className={styles.icon}>
        <TrashIcon item={item} />
      </span>
      <span className={styles.words}>
        <span className={styles.name}>
          <ItemName name={item.name} />
        </span>
        <span className={styles.place} title={place}>
          {place}
        </span>
      </span>
      <span title={formatMoment(item.removedAt)}>{formatDay(item.removedAt)}</span>
      <span title={item.expiresAt ? formatMoment(item.expiresAt) : undefined}>
        {timeLeft(item)}
      </span>
    </>
  );
}
