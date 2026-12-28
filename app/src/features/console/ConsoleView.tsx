import { useVirtualizer } from '@tanstack/react-virtual';
import { Copy, Logs } from 'lucide-react';
import { useEffect, useMemo, useRef, useState } from 'react';
import { t } from '@/i18n';
import { useMemory } from '@/state/memory';
import { openItem } from '@/state/tabs';
import { useTree } from '@/state/tree';
import { Button } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { namedOr } from '@/ui/ItemName';
import { ContextMenu } from '@/ui/Menu';
import { Banner, EmptyState } from '@/ui/Notice';
import { ShowSecrets } from '../parts/Masked';
import { ConsoleBar } from './ConsoleBar';
import styles from './ConsoleView.module.css';
import { EntryRow } from './EntryRow';
import { type Filter, isShown, linesOf, textOf } from './entries';
import { showSecrets, useUnmasked } from './masking';
import { sourceOf } from './source';
import { useConsole } from './state';

const ROW = 26;
/** Còn cách đáy chừng này điểm ảnh thì coi như đang đọc dòng mới nhất. */
const NEAR_END = 24;

/** Mọi thứ đã gửi, đã nhận và đã in ra từ script. */
export function ConsoleView() {
  const { entries, isCut } = useConsole();
  const [filter, setFilter] = useState<Filter>('all');
  const [query, setQuery] = useState('');
  const [open, setOpen] = useState<ReadonlySet<number>>(new Set());
  // Đổi tên hay xóa request thì tên và nút mở ở từng dòng phải đổi theo.
  useTree((state) => state.nodes);
  const [timed, setTimed] = useMemory('console time', true, 'app');
  const unmasked = useUnmasked();
  const box = useRef<HTMLDivElement>(null);
  const atEnd = useRef(true);
  const shown = useMemo(
    () => entries.filter((entry) => isShown(entry, filter, query)),
    [entries, filter, query],
  );
  const lines = useMemo(() => linesOf(shown), [shown]);
  const list = useVirtualizer({
    count: lines.length,
    getScrollElement: () => box.current,
    estimateSize: () => ROW,
    overscan: 10,
    // Dòng cũ bị bỏ ở đầu thì dòng đang đọc phải đứng yên.
    anchorTo: atEnd.current ? 'start' : 'end',
    paddingStart: isCut ? ROW : 0,
    getItemKey: (index) => lines[index]?.entry.id ?? index,
  });
  useEffect(() => {
    if (atEnd.current && lines.length) list.scrollToIndex(lines.length - 1, { align: 'end' });
  }, [lines, list]);

  const toggle = (id: number) => {
    const next = new Set(open);
    if (!next.delete(id)) next.add(id);
    setOpen(next);
  };

  return (
    <div className={styles.console}>
      <ConsoleBar
        filter={filter}
        onFilter={setFilter}
        query={query}
        onQuery={setQuery}
        timed={timed}
        onTimed={setTimed}
        shown={shown}
        isEmpty={!entries.length}
      />
      {unmasked && (
        <Banner
          kind="warn"
          actions={
            <Button size="sm" onClick={() => void showSecrets(false)}>
              {t('Che lại')}
            </Button>
          }
        >
          {t(
            'Console đang hiện giá trị bí mật. Giá trị lấy từ két thì chỉ hiện ở những lần gửi sau khi bật. Mở lại app là che như cũ.',
          )}
        </Banner>
      )}
      {shown.length === 0 && (
        <EmptyState
          icon={Logs}
          title={entries.length ? t('Không có dòng nào khớp') : t('Console đang trống')}
        >
          {!entries.length &&
            t('Gửi một request để xem từng lượt đi về. Script in ra đây bằng console.log.')}
        </EmptyState>
      )}
      <ContextMenu
        items={(target) => {
          const id = Number(target.closest<HTMLElement>('[data-entry]')?.dataset.entry);
          const entry = lines.find((line) => line.entry.id === id)?.entry;
          const source = entry && sourceOf(entry);
          return entry
            ? [
                {
                  label: t('Chép dòng này'),
                  icon: Copy,
                  onSelect: () => void copyText(textOf(entry)),
                },
                source && {
                  label: t('Mở {name}', { name: namedOr(source.name) }),
                  onSelect: () => openItem(source.id),
                },
              ]
            : [];
        }}
      >
        <div
          ref={box}
          role="log"
          aria-label="Console"
          // biome-ignore lint/a11y/noNoninteractiveTabindex: WebKit chỉ cuộn bằng phím khi khung đã nhận focus.
          tabIndex={0}
          className={styles.list}
          hidden={shown.length === 0}
          onScroll={({ currentTarget: { scrollHeight, scrollTop, clientHeight } }) => {
            atEnd.current = scrollHeight - scrollTop - clientHeight < NEAR_END;
          }}
        >
          <div className={styles.space} style={{ height: list.getTotalSize() }}>
            {isCut && (
              <p className={styles.cut}>{t('Các dòng cũ hơn đã được bỏ để đỡ tốn bộ nhớ')}</p>
            )}
            {list.getVirtualItems().map(({ index, key, start }) => {
              const line = lines[index];
              const source = line && sourceOf(line.entry);
              return (
                line && (
                  <div
                    key={key}
                    ref={list.measureElement}
                    data-index={index}
                    data-entry={line.entry.id}
                    className={styles.place}
                    style={{ transform: `translateY(${start}px)` }}
                  >
                    <ShowSecrets value={unmasked}>
                      <EntryRow
                        line={line}
                        timed={timed}
                        open={open.has(line.entry.id)}
                        onToggle={() => toggle(line.entry.id)}
                        onOpenSource={source ? () => openItem(source.id) : undefined}
                      />
                    </ShowSecrets>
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
