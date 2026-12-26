import { defaultRangeExtractor, useVirtualizer } from '@tanstack/react-virtual';
import { type RefObject, useEffect, useLayoutEffect, useRef, useState } from 'react';
import type { CookieView } from '@/engine/api';
import { t } from '@/i18n';
import { CookieRow } from './CookieRow';
import styles from './CookieTable.module.css';
import { keyOf } from './domains';
import { slotNow, useJar } from './state';

/** Chiều cao một dòng không có lỗi, và của hàng tên cột. */
const ROW = 33;
const HEAD = 26;
const COLUMNS = 9;

/** Bảng sửa được ngay tại chỗ: Enter hoặc rời ô là ghi, Esc là bỏ. */
export function CookieTable({ cookies }: { cookies: CookieView[] }) {
  const scroll = useRef<HTMLDivElement>(null);
  const table = useRef<HTMLTableElement>(null);
  useKeepFocus(table);
  // Dòng vừa được đụng tới không bị gỡ ra khi cuộn đi, để chữ đang gõ dở ở đó không mất.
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
  // Khoảng trống thay cho những dòng không vẽ, để thanh cuộn dài đúng như cả bảng. Các dòng vẽ ra
  // vẫn do bảng tự xếp, nên dòng cao lên vì có lỗi cũng không đè lên dòng khác.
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
            <th className={styles.name}>{t('Tên')}</th>
            <th>{t('Giá trị')}</th>
            <th className={styles.path}>{t('Đường dẫn')}</th>
            <th className={styles.until}>{t('Hết hạn')}</th>
            <th className={styles.secure} title={t('Chỉ gửi qua HTTPS')}>
              Secure
            </th>
            <th
              className={styles.httpOnly}
              title={t('Trang web không đọc được cookie này bằng JavaScript')}
            >
              HttpOnly
            </th>
            <th className={styles.sameSite}>SameSite</th>
            <th className={styles.subdomains} title={t('Gửi cho cả các tên miền con')}>
              {t('Tên miền con')}
            </th>
            <th className={styles.buttons}>
              <span className="sr-only">{t('Việc khác')}</span>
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

/** Đổi tên hay đường dẫn thì dòng được vẽ lại từ đầu, con trỏ phải theo sang dòng mới. */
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
