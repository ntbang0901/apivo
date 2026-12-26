import { type ReactNode, useState } from 'react';
import { t } from '@/i18n';
import styles from './ExportDialog.module.css';

const SHOWN = 4;

/** Danh sách dài thì gấp lại, để nút Xuất và những phần sau không bị đẩy khỏi màn hình. */
export function Folded<T>({ entries, render }: { entries: T[]; render: (entry: T) => ReactNode }) {
  const [isAll, setAll] = useState(false);
  // Giấu đúng một dòng thì nút mở ra còn dài bằng chính dòng đó.
  const shown = isAll || entries.length <= SHOWN + 1 ? entries : entries.slice(0, SHOWN);
  const more = entries.length - shown.length;
  return (
    <ul className={styles.rows}>
      {shown.map(render)}
      {more > 0 && (
        <li>
          <button type="button" className={styles.link} onClick={() => setAll(true)}>
            {t('Xem thêm {count} chỗ', { count: more })}
          </button>
        </li>
      )}
    </ul>
  );
}
