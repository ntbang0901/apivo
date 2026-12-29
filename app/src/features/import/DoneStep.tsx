import { ArrowRight } from 'lucide-react';
import { variableTools } from '@/editor/tools';
import type { DoneNote } from '@/engine/api';
import { sentence, t } from '@/i18n';
import { toast } from '@/ui/toast';
import styles from './DoneStep.module.css';
import { unlistedWords } from './FileNotes';
import { openReview } from './open';
import { reveal } from './state';

interface Props {
  notes: DoneNote[];
  unlisted: number;
  onLeave: () => void;
}

/** Places that did not carry over completely. Clicking a row goes to that item. */
export function DoneStep({ notes, unlisted, onLeave }: Props) {
  const files = [...new Set(notes.map(({ file }) => file))];
  const go = (id: string, variable: string | null) => {
    onLeave();
    // A collection opens on its overview, which says nothing about its variables.
    if (variable) void variableTools().open?.(id, variable);
    else reveal(id);
    toast(t('{count} {count:item|items} left to review', { count: notes.length + unlisted }), {
      action: { label: t('Open the list again'), run: openReview },
    });
  };
  return (
    <>
      <p className={styles.about}>{t('Everything is in the workspace. Review the items below.')}</p>
      {files.map((file) => (
        <section key={file} className={styles.group}>
          {files.length > 1 && <h3 className={styles.file}>{file || t('Pasted text')}</h3>}
          {notes
            .filter((note) => note.file === file)
            .map((note, index) => (
              <Line key={index} note={note} onOpen={go} />
            ))}
        </section>
      ))}
      {unlisted > 0 && <p className={styles.about}>{unlistedWords(unlisted)}</p>}
    </>
  );
}

function Line({
  note,
  onOpen,
}: {
  note: DoneNote;
  onOpen: (id: string, variable: string | null) => void;
}) {
  const { place, text, item, variable } = note;
  const words = (
    <span className={styles.words}>
      {place && <strong>{place}</strong>}
      <span>{sentence(text)}</span>
    </span>
  );
  if (!item) return <div className={styles.line}>{words}</div>;
  return (
    <button type="button" className={styles.line} onClick={() => onOpen(item, variable)}>
      {words}
      <ArrowRight size={14} aria-hidden />
    </button>
  );
}
