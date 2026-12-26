import clsx from 'clsx';
import { Link2, PencilLine } from 'lucide-react';
import { t } from '@/i18n';
import { type Linked, useLinked, writeHere } from '@/state/linked';
import { partHolding } from '@/state/requestParts';
import { Button } from '@/ui/Button';
import { namedOr } from '@/ui/ItemName';
import { editThere, reuse } from './actions';
import styles from './LinkLine.module.css';
import { partName } from './parts';

interface Props {
  id: string;
  section: string;
  /** Các trường của request mà mục này sửa. */
  holds?: string[] | undefined;
}

/**
 * Dòng trên đầu mỗi mục của request theo bản gốc: mục này theo ai, và sửa ở đâu. Cao bằng nhau ở mọi
 * trạng thái, để ô đang gõ không nhảy đi khi câu hỏi hiện ra.
 */
export function LinkLine({ id, section, holds }: Props) {
  const linked = useLinked(id);
  if (!linked?.origin) return null;
  if (linked.undecided.length) return <Question id={id} section={section} linked={linked} />;
  // Mục của tính năng khác nói nó sửa trường nào, còn mục không nói thì mang tên của trường.
  const part = partHolding(holds?.[0] ?? section);
  if (!part) return null;
  const { name } = linked.origin;
  return linked.own.includes(part) ? (
    <div className={styles.line}>
      <PencilLine size={13} aria-hidden />
      <span className={styles.words}>{t('Viết riêng ở đây, không theo “{name}”', { name })}</span>
      <Button size="sm" variant="ghost" onClick={() => void reuse(id, part)}>
        {t('Dùng lại bản gốc')}
      </Button>
    </div>
  ) : (
    <div className={styles.line}>
      <Link2 size={13} aria-hidden />
      <span className={styles.words}>{t('Theo “{name}”', { name })}</span>
      <Button size="sm" variant="ghost" onClick={() => writeHere(id, [part])}>
        {t('Sửa riêng ở đây')}
      </Button>
    </div>
  );
}

function Question({ id, section, linked }: Omit<Props, 'holds'> & { linked: Linked }) {
  const { origin, undecided, copies } = linked;
  const values = { parts: undecided.map(partName).join(', '), name: namedOr(origin?.name) };
  const text = t('{parts} đang theo “{name}”. Sửa ở đâu?', values);
  return (
    <div role="status" className={clsx(styles.line, styles.question)}>
      <Link2 size={13} aria-hidden />
      <span className={styles.words} title={text}>
        {text}
      </span>
      <Button size="sm" onClick={() => writeHere(id, undecided)}>
        {t('Sửa riêng ở đây')}
      </Button>
      <Button size="sm" onClick={() => void editThere(id, undecided, section)}>
        {t('Sửa bản gốc ({count} bản theo)', { count: copies })}
      </Button>
    </div>
  );
}
