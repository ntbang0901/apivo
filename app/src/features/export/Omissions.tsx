import type { ExportNote } from '@/engine/api';
import { sentence, t } from '@/i18n';
import { openItem } from '@/state/tabs';
import styles from './ExportDialog.module.css';
import { Folded } from './Folded';

/** Cùng một lý do gặp ở nhiều phần tử thì chỉ nói lý do một lần. */
function grouped(notes: ExportNote[]): [string, ExportNote[]][] {
  const groups = new Map<string, ExportNote[]>();
  for (const note of notes) {
    const group = groups.get(note.text);
    if (group) group.push(note);
    else groups.set(note.text, [note]);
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
            entries={group}
            render={({ item, name }) => (
              <li key={item}>
                <button type="button" className={styles.link} onClick={() => go(item)}>
                  {name}
                </button>
              </li>
            )}
          />
        </div>
      ))}
    </section>
  );
}
