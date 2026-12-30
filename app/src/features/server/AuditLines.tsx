import { useVirtualizer } from '@tanstack/react-virtual';
import { Ban, ChevronRight } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import type { AuditLine } from '@/engine/api';
import { t } from '@/i18n';
import { sentenceOf } from './auditWords';
import styles from './server.module.css';
import { momentOf } from './words';

/** The rows of the log, only those on screen drawn. `more` asks for the next page. */
export function AuditLines({
  lines,
  names,
  isStale = false,
  more,
}: {
  lines: AuditLine[];
  names: Map<string, string>;
  /** Other lines are on their way to take the place of these. */
  isStale?: boolean;
  more: (() => void) | null;
}) {
  const box = useRef<HTMLDivElement>(null);
  const [open, setOpen] = useState<number | null>(null);
  const list = useVirtualizer({
    count: lines.length,
    getScrollElement: () => box.current?.parentElement ?? null,
    getItemKey: (index) => lines[index]?.seq ?? index,
    estimateSize: () => 33,
    scrollMargin: box.current?.offsetTop ?? 0,
    overscan: 10,
  });
  const rows = list.getVirtualItems();
  const last = rows.at(-1)?.index ?? 0;
  // biome-ignore lint/correctness/useExhaustiveDependencies: asks again only when the end is reached
  useEffect(() => {
    if (last >= lines.length - 20) more?.();
  }, [last, lines.length]);
  const offset = (rows[0]?.start ?? 0) - list.options.scrollMargin;
  return (
    <div
      ref={box}
      className={styles.lines}
      aria-busy={isStale || undefined}
      style={{ height: list.getTotalSize() }}
    >
      <ol className={styles.log} style={{ transform: `translateY(${Math.max(0, offset)}px)` }}>
        {rows.map((row) => {
          const line = lines[row.index] as AuditLine;
          const isOpen = open === line.seq;
          return (
            <li
              key={row.key}
              ref={list.measureElement}
              data-index={row.index}
              className={styles.entry}
            >
              <button
                type="button"
                aria-expanded={isOpen}
                onClick={() => setOpen(isOpen ? null : line.seq)}
              >
                <ChevronRight size={14} aria-hidden className={styles.twist} />
                <time className={styles.dim}>{momentOf(line.at)}</time>
                <span>{!line.allowed && <Ban size={14} aria-label={t('Refused')} />}</span>
                <span className={styles.sentence}>{sentenceOf(line, names)}</span>
              </button>
              {isOpen && <Details line={line} />}
            </li>
          );
        })}
      </ol>
    </div>
  );
}

function Details({ line }: { line: AuditLine }) {
  return (
    <dl className={`${styles.facts} selectable`}>
      <dt>{t('IP address')}</dt>
      <dd>{line.ip ?? t('None§value')}</dd>
      <dt>{t('Action§audit')}</dt>
      <dd className={styles.mono}>{line.act}</dd>
      <dt>{t('Object§audit')}</dt>
      <dd className={styles.mono}>{line.place}</dd>
      {line.detail !== null && (
        <>
          <dt>{t('Details')}</dt>
          <dd className={styles.mono}>{JSON.stringify(line.detail)}</dd>
        </>
      )}
    </dl>
  );
}
