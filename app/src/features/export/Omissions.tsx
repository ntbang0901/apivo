import type { ExportNote } from '@/engine/api';
import { sentence, t } from '@/i18n';
import { openItem } from '@/state/tabs';
import { GLOBALS, nodeOf } from '@/state/tree';
import styles from './ExportDialog.module.css';
import { Folded } from './Folded';
import { noteText, placeName } from './texts';

/** The same reason on several items is stated once. */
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
    <section className={styles.part} aria-label={t('Not carried into the file')}>
      <h3>{t('Left out, or carried differently')}</h3>
      {grouped(notes).map(([text, group]) => (
        <div key={text} className={styles.group}>
          <p>{sentence(text)}</p>
          <Folded
            // Things about the whole workspace have no item to open.
            entries={group.filter((note) => note.item)}
            render={(note) => (
              <li key={note.item}>
                {/* Monitors are not in the tree, so there is no tab to open. */}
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
