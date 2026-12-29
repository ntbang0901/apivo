import { type ReactNode, useState } from 'react';
import { t } from '@/i18n';
import styles from './ExportDialog.module.css';

const SHOWN = 4;

/** A long list is folded, so the Export button and what follows are not pushed off screen. */
export function Folded<T>({ entries, render }: { entries: T[]; render: (entry: T) => ReactNode }) {
  const [isAll, setAll] = useState(false);
  // When exactly one line is hidden, the button to show it is as long as the line.
  const shown = isAll || entries.length <= SHOWN + 1 ? entries : entries.slice(0, SHOWN);
  const more = entries.length - shown.length;
  return (
    <ul className={styles.rows}>
      {shown.map(render)}
      {more > 0 && (
        <li>
          <button type="button" className={styles.link} onClick={() => setAll(true)}>
            {t('Show {count} more', { count: more })}
          </button>
        </li>
      )}
    </ul>
  );
}
