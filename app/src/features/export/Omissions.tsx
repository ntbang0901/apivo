import type { ExportNote } from '@/engine/api';
import { sentence, t } from '@/i18n';
import { openItem } from '@/state/tabs';
import { GLOBALS, nodeOf } from '@/state/tree';
import styles from './ExportDialog.module.css';
import { Folded } from './Folded';
import { noteText, placeName } from './texts';

/** Cùng một lý do gặp ở nhiều phần tử thì chỉ nói lý do một lần. */
function grouped(notes: ExportNote[]): [string, ExportNote[]][] {
  const groups = new Map<string, ExportNote[]>();
  for (const note of notes) {
    const text = noteText(note.note);
    const group = groups.get(text);
    if (group) group.push(note);
    else groups.set(text, [note]);
  }
  return [...groups];
}

export function Omissions({ notes, onLeave }: { notes: ExportNote[]; onLeave: () => void }) {
  if (!notes.length) return null;
  const go = (item: string) => {
    onLeave();
    openItem(item);
  };
  return (
    <section className={styles.part} aria-label={t('Không đi theo file')}>
      <h3>{t('Không đi theo file, hoặc đi theo cách khác')}</h3>
      {grouped(notes).map(([text, group]) => (
        <div key={text} className={styles.group}>
          <p>{sentence(text)}</p>
          <Folded
            // Chuyện của cả workspace thì không có phần tử nào để mở.
            entries={group.filter((note) => note.item)}
            render={(note) => (
              <li key={note.item}>
                {/* Monitor không nằm trong cây nên không có tab nào để mở. */}
                {nodeOf(note.item) || note.item === GLOBALS ? (
                  <button type="button" className={styles.link} onClick={() => go(note.item)}>
                    {placeName(note)}
                  </button>
                ) : (
                  placeName(note)
                )}
              </li>
            )}
          />
        </div>
      ))}
    </section>
  );
}
