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
/** Within this many pixels of the bottom counts as reading the newest line. */
const NEAR_END = 24;

/** Everything sent, received and printed by scripts. */
export function ConsoleView() {
  const { entries, isCut } = useConsole();
  const [filter, setFilter] = useState<Filter>('all');
  const [query, setQuery] = useState('');
  const [open, setOpen] = useState<ReadonlySet<number>>(new Set());
  // Renaming or deleting a request has to change the name and open button on each line.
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
    // When old lines are dropped from the top, the line being read must not move.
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
              {t('Hide them')}
            </Button>
          }
        >
          {t(
            'The console is showing secret values. Values from the vault only show for sends made after this was turned on. They are hidden again when the app restarts.',
          )}
        </Banner>
      )}
      {shown.length === 0 && (
        <EmptyState
          icon={Logs}
          title={entries.length ? t('No matching lines') : t('The console is empty')}
        >
          {!entries.length &&
            t('Send a request to see every round trip. Scripts print here with console.log.')}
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
                  label: t('Copy this line'),
                  icon: Copy,
                  onSelect: () => void copyText(textOf(entry)),
                },
                source && {
                  label: t('Open {name}', { name: namedOr(source.name) }),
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
          // biome-ignore lint/a11y/noNoninteractiveTabindex: WebKit only scrolls by keyboard once the pane has focus.
          tabIndex={0}
          className={styles.list}
          hidden={shown.length === 0}
          onScroll={({ currentTarget: { scrollHeight, scrollTop, clientHeight } }) => {
            atEnd.current = scrollHeight - scrollTop - clientHeight < NEAR_END;
          }}
        >
          <div className={styles.space} style={{ height: list.getTotalSize() }}>
            {isCut && <p className={styles.cut}>{t('Older lines were removed to save memory')}</p>}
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
