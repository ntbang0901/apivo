import { type RefObject, useEffect, useLayoutEffect, useRef } from 'react';
import type { CookieView } from '@/engine/api';
import { t } from '@/i18n';
import { CookieRow } from './CookieRow';
import styles from './CookieTable.module.css';
import { keyOf } from './domains';
import { slotNow, useJar } from './state';

/** Bảng sửa được ngay tại chỗ: Enter hoặc rời ô là ghi, Esc là bỏ. */
export function CookieTable({ cookies }: { cookies: CookieView[] }) {
  const table = useRef<HTMLTableElement>(null);
  useKeepFocus(table);
  return (
    <div className={styles.scroll}>
      <table ref={table} className={styles.table}>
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
        <tbody>
          {cookies.map((cookie) => (
            <CookieRow key={keyOf(cookie)} cookie={cookie} />
          ))}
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
