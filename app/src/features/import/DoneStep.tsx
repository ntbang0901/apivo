import { ArrowRight } from 'lucide-react';
import type { DoneNote } from '@/engine/api';
import { sentence, t } from '@/i18n';
import { toast } from '@/ui/toast';
import styles from './DoneStep.module.css';
import { openReview } from './open';
import { reveal } from './state';

interface Props {
  notes: DoneNote[];
  onLeave: () => void;
}

/** Những chỗ không chuyển được trọn vẹn. Bấm một dòng để tới đúng phần tử đó. */
export function DoneStep({ notes, onLeave }: Props) {
  const files = [...new Set(notes.map(({ file }) => file))];
  const go = (id: string) => {
    onLeave();
    reveal(id);
    toast(t('Còn {count} chỗ cần xem lại', { count: notes.length }), {
      action: { label: t('Mở lại danh sách'), run: openReview },
    });
  };
  return (
    <>
      <p className={styles.about}>
        {t(
          'Mọi thứ đã vào workspace. Những chỗ dưới đây nên xem lại vì s1post làm khác với app cũ.',
        )}
      </p>
      {files.map((file) => (
        <section key={file} className={styles.group}>
          {files.length > 1 && <h3 className={styles.file}>{file || t('Chữ vừa dán')}</h3>}
          {notes
            .filter((note) => note.file === file)
            .map((note, index) => (
              <Line key={index} note={note} onOpen={go} />
            ))}
        </section>
      ))}
    </>
  );
}

function Line({ note, onOpen }: { note: DoneNote; onOpen: (id: string) => void }) {
  const { place, text, item } = note;
  const words = (
    <span className={styles.words}>
      {place && <strong>{place}</strong>}
      <span>{sentence(text)}</span>
    </span>
  );
  if (!item) return <div className={styles.line}>{words}</div>;
  return (
    <button type="button" className={styles.line} onClick={() => onOpen(item)}>
      {words}
      <ArrowRight size={14} aria-hidden />
    </button>
  );
}
