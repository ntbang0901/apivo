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
  /** The request fields this section edits. */
  holds?: string[] | undefined;
}

/**
 * The line on top of each section of a linked request: who this section follows, and where to edit. Same
 * height in every state, so the field being typed does not jump when the question appears.
 */
export function LinkLine({ id, section, holds }: Props) {
  const linked = useLinked(id);
  if (!linked?.origin) return null;
  if (linked.undecided.length) return <Question id={id} section={section} linked={linked} />;
  // Sections of other features say which fields they edit; one that does not carries the field name.
  const part = partHolding(holds?.[0] ?? section);
  if (!part) return null;
  const { name } = linked.origin;
  return linked.own.includes(part) ? (
    <div className={styles.line}>
      <PencilLine size={13} aria-hidden />
      <span className={styles.words}>{t('Written here, not following “{name}”', { name })}</span>
      <Button size="sm" variant="ghost" onClick={() => void reuse(id, part)}>
        {t('Use the original')}
      </Button>
    </div>
  ) : (
    <div className={styles.line}>
      <Link2 size={13} aria-hidden />
      <span className={styles.words}>{t('Follows “{name}”', { name })}</span>
      <Button size="sm" variant="ghost" onClick={() => writeHere(id, [part])}>
        {t('Only here')}
      </Button>
    </div>
  );
}

function Question({ id, section, linked }: Omit<Props, 'holds'> & { linked: Linked }) {
  const { origin, undecided, copies } = linked;
  const values = { parts: undecided.map(partName).join(', '), name: namedOr(origin?.name) };
  const text = t('{parts}: from “{name}”. Edit where?', values);
  return (
    <div role="status" className={clsx(styles.line, styles.question)}>
      <Link2 size={13} aria-hidden />
      <span className={styles.words} title={text}>
        {text}
      </span>
      <Button size="sm" onClick={() => writeHere(id, undecided)}>
        {t('Only here')}
      </Button>
      <Button size="sm" onClick={() => void editThere(id, undecided, section)}>
        {t('The original ({count} {count:copy|copies})', { count: copies })}
      </Button>
    </div>
  );
}
