import { useState } from 'react';
import type { ImportNote } from '@/engine/api';
import { sentence, t } from '@/i18n';
import styles from './FileNotes.module.css';

const SHOWN_NOTES = 5;

export const unlistedWords = (count: number) =>
  t('{count} more {count:note|notes} not listed here', { count });

/** Vài trăm lời chú mà hiện hết thì đẩy mọi lựa chọn bên dưới ra khỏi màn hình. */
export function FileNotes({ notes, unlisted }: { notes: ImportNote[]; unlisted: number }) {
  const [isAll, setIsAll] = useState(false);
  // Giấu đúng một dòng thì nút mở ra còn dài bằng chính dòng đó.
  const shown = isAll || notes.length <= SHOWN_NOTES + 1 ? notes : notes.slice(0, SHOWN_NOTES);
  const more = notes.length - shown.length;
  return (
    <div className={styles.notes}>
      <ul>
        {shown.map(({ place, text }, index) => (
          <li key={index}>
            {place && <strong>{place}</strong>}
            {place ? ': ' : ''}
            {place ? text : sentence(text)}
          </li>
        ))}
        {unlisted > 0 && more === 0 && <li>{unlistedWords(unlisted)}</li>}
      </ul>
      {more > 0 && (
        <button type="button" className={styles.more} onClick={() => setIsAll(true)}>
          {t('Show {count} more', { count: more })}
        </button>
      )}
    </div>
  );
}
