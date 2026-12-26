import clsx from 'clsx';
import { Link2, PencilLine } from 'lucide-react';
import type { LinkPart } from '@/engine/api';
import { t } from '@/i18n';
import { type Linked, useLinked, writeHere } from '@/state/linked';
import { Button } from '@/ui/Button';
import { namedOr } from '@/ui/ItemName';
import { editThere, reuse } from './actions';
import styles from './LinkLine.module.css';
import { partName } from './parts';

/** Những mục của khung soạn mang cùng tên với phần mà nó sửa. */
const SECTIONS: string[] = [
  'params',
  'auth',
  'headers',
  'body',
  'scripts',
  'settings',
  'docs',
] satisfies LinkPart[];

/**
 * Dòng trên đầu mỗi mục của request theo bản gốc: mục này theo ai, và sửa ở đâu. Cao bằng nhau ở mọi
 * trạng thái, để ô đang gõ không nhảy đi khi câu hỏi hiện ra.
 */
export function LinkLine({ id, section }: { id: string; section: string }) {
  const linked = useLinked(id);
  if (!linked?.origin) return null;
  if (linked.undecided.length) return <Question id={id} section={section} linked={linked} />;
  const part = SECTIONS.includes(section) ? (section as LinkPart) : null;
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

function Question({ id, section, linked }: { id: string; section: string; linked: Linked }) {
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
