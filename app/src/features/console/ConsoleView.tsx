import { useVirtualizer } from '@tanstack/react-virtual';
import { Copy, Terminal, Trash2 } from 'lucide-react';
import { useEffect, useMemo, useRef, useState } from 'react';
import type { ConsoleEntry } from '@/engine/api';
import { formatDate, t } from '@/i18n';
import { openItem } from '@/state/tabs';
import { nodeOf } from '@/state/tree';
import { IconButton } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { ContextMenu } from '@/ui/Menu';
import { EmptyState } from '@/ui/Notice';
import { SearchField } from '@/ui/TextField';
import { Segmented } from '@/ui/Toggle';
import styles from './ConsoleView.module.css';
import { EntryRow } from './EntryRow';
import { type Filter, isShown, textOf } from './entries';
import { clearConsole, useConsole } from './state';

const TIME = { hour: '2-digit', minute: '2-digit', second: '2-digit' } as const;
/** Còn cách đáy chừng này điểm ảnh thì coi như đang đọc dòng mới nhất. */
const NEAR_END = 24;

const lineOf = (entry: ConsoleEntry) =>
  [formatDate(entry.at, TIME), entry.name, textOf(entry)].filter(Boolean).join('  ');

/** Mọi thứ đã gửi, đã nhận và đã in ra từ script. */
export function ConsoleView() {
  const entries = useConsole((state) => state.entries);
  const [filter, setFilter] = useState<Filter>('all');
  const [query, setQuery] = useState('');
  const [open, setOpen] = useState<ReadonlySet<number>>(new Set());
  const box = useRef<HTMLDivElement>(null);
  const atEnd = useRef(true);
  const shown = useMemo(
    () => entries.filter((entry) => isShown(entry, filter, query)),
    [entries, filter, query],
  );
  const list = useVirtualizer({
    count: shown.length,
    getScrollElement: () => box.current,
    estimateSize: () => 26,
    overscan: 10,
    getItemKey: (index) => shown[index]?.id ?? index,
  });
  useEffect(() => {
    if (atEnd.current && shown.length) list.scrollToIndex(shown.length - 1, { align: 'end' });
  }, [shown, list]);

  const toggle = (id: number) => {
    const next = new Set(open);
    if (!next.delete(id)) next.add(id);
    setOpen(next);
  };

  return (
    <div className={styles.console}>
      <div className={styles.bar}>
        <Segmented<Filter>
          label={t('Lọc theo loại')}
          value={filter}
          options={[
            { value: 'all', label: t('Tất cả') },
            { value: 'error', label: t('Lỗi') },
            { value: 'warn', label: t('Cảnh báo') },
            { value: 'log', label: t('Script in ra') },
            { value: 'network', label: t('Mạng') },
          ]}
          onChange={setFilter}
        />
        <SearchField
          label={t('Tìm trong console')}
          value={query}
          onChange={setQuery}
          className={styles.search}
        />
        <IconButton
          label={t('Chép các dòng đang hiện')}
          icon={Copy}
          size="sm"
          disabled={!shown.length}
          onClick={() => void copyText(shown.map(lineOf).join('\n'))}
        />
        <IconButton
          label={t('Xóa console')}
          icon={Trash2}
          size="sm"
          disabled={!entries.length}
          onClick={() => void clearConsole()}
        />
      </div>
      {shown.length === 0 && (
        <EmptyState
          icon={Terminal}
          title={entries.length ? t('Không có dòng nào khớp') : t('Console đang trống')}
        >
          {!entries.length &&
            t('Gửi một request để xem từng lượt đi về. Script in ra đây bằng console.log.')}
        </EmptyState>
      )}
      <ContextMenu
        items={(target) => {
          const id = Number(target.closest<HTMLElement>('[data-entry]')?.dataset.entry);
          const entry = shown.find((one) => one.id === id);
          const item = nodeOf(entry?.item);
          return entry
            ? [
                {
                  label: t('Chép dòng này'),
                  icon: Copy,
                  onSelect: () => void copyText(textOf(entry)),
                },
                item && {
                  label: t('Mở {name}', { name: item.name }),
                  onSelect: () => openItem(item.id),
                },
              ]
            : [];
        }}
      >
        <div
          ref={box}
          role="log"
          aria-label="Console"
          className={styles.list}
          hidden={shown.length === 0}
          onScroll={({ currentTarget: { scrollHeight, scrollTop, clientHeight } }) => {
            atEnd.current = scrollHeight - scrollTop - clientHeight < NEAR_END;
          }}
        >
          <div className={styles.space} style={{ height: list.getTotalSize() }}>
            {list.getVirtualItems().map(({ index, key, start }) => {
              const entry = shown[index];
              return (
                entry && (
                  <div
                    key={key}
                    ref={list.measureElement}
                    data-index={index}
                    data-entry={entry.id}
                    className={styles.place}
                    style={{ transform: `translateY(${start}px)` }}
                  >
                    <EntryRow
                      entry={entry}
                      open={open.has(entry.id)}
                      onToggle={() => toggle(entry.id)}
                    />
                  </div>
                )
              );
            })}
          </div>
        </div>
      </ContextMenu>
    </div>
  );
}
