import { defaultRangeExtractor, useVirtualizer } from '@tanstack/react-virtual';
import { type RefObject, useEffect, useLayoutEffect, useRef, useState } from 'react';
import type { CookieView } from '@/engine/api';
import { t } from '@/i18n';
import { CookieRow } from './CookieRow';
import styles from './CookieTable.module.css';
import { keyOf } from './domains';
import { slotNow, useJar } from './state';

/** Height of a row without errors, and of the column heading row. */
const ROW = 33;
const HEAD = 26;
const COLUMNS = 9;

/** The table is edited in place: Enter or leaving a field saves, Esc discards. */
export function CookieTable({ cookies }: { cookies: CookieView[] }) {
  const scroll = useRef<HTMLDivElement>(null);
  const table = useRef<HTMLTableElement>(null);
  useKeepFocus(table);
  // The row just touched is not removed when scrolled away, so half-typed text there is not lost.
  const [held, setHeld] = useState<string | null>(null);
  const heldKey = held === null ? null : slotNow(held);
  const heldAt = cookies.findIndex((cookie) => keyOf(cookie) === heldKey);
  const rows = useVirtualizer({
    count: cookies.length,
    getScrollElement: () => scroll.current,
    estimateSize: () => ROW,
    overscan: 12,
    scrollMargin: HEAD,
    getItemKey: (index) => (cookies[index] ? keyOf(cookies[index]) : index),
    rangeExtractor: (range) => {
      const seen = defaultRangeExtractor(range);
      if (heldAt < 0 || seen.includes(heldAt)) return seen;
      return [...seen, heldAt].sort((a, b) => a - b);
    },
  });
  const shown = rows.getVirtualItems();
  // Spacers stand in for rows not drawn, so the scroll bar is as long as the whole table. Drawn rows are
  // still laid out by the table, so a row made taller by an error does not overlap others.
  const gap = (height: number, key: string) =>
    height > 0 && (
      <tr key={key} aria-hidden>
        <td colSpan={COLUMNS} className={styles.gap} style={{ height }} />
      </tr>
    );
  return (
    <div ref={scroll} className={styles.scroll}>
      <table ref={table} className={styles.table} aria-rowcount={cookies.length + 1}>
        <thead>
          <tr>
            <th className={styles.name}>{t('Name')}</th>
            <th>{t('Value')}</th>
            <th className={styles.path}>{t('Path')}</th>
            <th className={styles.until}>{t('Expires')}</th>
            <th className={styles.secure} title={t('Sent over HTTPS only')}>
              Secure
            </th>
            <th className={styles.httpOnly} title={t("Pages can't read it with JavaScript")}>
              HttpOnly
            </th>
            <th className={styles.sameSite}>SameSite</th>
            <th className={styles.subdomains} title={t('Send to subdomains too')}>
              {t('Subdomains')}
            </th>
            <th className={styles.buttons}>
              <span className="sr-only">{t('More actions')}</span>
            </th>
          </tr>
        </thead>
        <tbody
          onFocus={({ target }) => {
            const row = target.closest<HTMLElement>('[data-row]')?.dataset.row;
            if (row) setHeld(row);
          }}
        >
          {shown.flatMap(({ index, key, start }, at) => {
            const cookie = cookies[index];
            if (!cookie) return [];
            const space = gap(start - (shown[at - 1]?.end ?? HEAD), `before ${String(key)}`);
            return [space, <CookieRow key={key} cookie={cookie} index={index} />];
          })}
          {gap(rows.getTotalSize() + HEAD - (shown.at(-1)?.end ?? HEAD), 'after')}
        </tbody>
      </table>
    </div>
  );
}

/** Renaming or changing the path redraws the row from scratch; focus has to follow to the new row. */
function useKeepFocus(table: RefObject<HTMLTableElement | null>) {
  const last = useRef<{ row: string; field: string } | null>(null);
  useEffect(
    () =>
      useJar.subscribe(() => {
        const focused = document.activeElement as HTMLElement | null;
        const row = focused?.closest<HTMLElement>('[data-row]')?.dataset.row;
        const field = focused?.dataset.field;
        last.current = row && field && table.current?.contains(focused) ? { row, field } : null;
      }),
    [table],
  );
  useLayoutEffect(() => {
    if (!last.current) return;
    const { row, field } = last.current;
    last.current = null;
    if (document.activeElement !== document.body) return;
    const rows = [...(table.current?.querySelectorAll<HTMLElement>('[data-row]') ?? [])];
    const found = rows.find((one) => one.dataset.row === slotNow(row));
    found?.querySelector<HTMLElement>(`[data-field="${field}"]`)?.focus();
  });
}
