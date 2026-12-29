import clsx from 'clsx';
import type { CallRecord } from '@/engine/api';
import { formatDate, sentence, t } from '@/i18n';
import { formatMs } from '@/i18n/units';
import { namedOr } from '@/ui/ItemName';
import { MethodLabel, StatusBadge } from '@/ui/Labels';
import { isNote, noteLabel, noteText } from './kind';
import styles from './Log.module.css';
import { shownPath } from './path';

interface Props {
  id: string;
  row: CallRecord;
  top: number;
  isSelected: boolean;
  onSelect: () => void;
}

/** One call in the log. */
export function Row({ id, row, top, isSelected, onSelect }: Props) {
  const used =
    (row.example ? namedOr(row.example.name) : null) ??
    (row.note ? sentence(row.note) : null) ??
    (row.kind === 'system' ? t('Answered by the mock itself') : '');
  return (
    // biome-ignore lint/a11y/useKeyWithClickEvents: keys are handled by the whole list
    <div
      id={id}
      role="option"
      aria-selected={isSelected}
      tabIndex={-1}
      className={clsx(styles.row, row.kind === 'system' && styles.system)}
      style={{ transform: `translateY(${top}px)` }}
      onClick={onSelect}
    >
      <span className={styles.time}>{formatDate(row.at, { timeStyle: 'medium' })}</span>
      {isNote(row) ? (
        <>
          <span className={styles.kind}>{noteLabel(row)}</span>
          <span
            className={clsx(styles.said, 'mono', row.method === 'error' && styles.failed)}
            title={noteText(row)}
          >
            {noteText(row)}
          </span>
        </>
      ) : (
        <>
          <MethodLabel method={row.method} />
          <span className={clsx(styles.path, 'mono')} title={row.path}>
            {shownPath(row.path)}
          </span>
          {row.status ? <StatusBadge status={row.status} /> : <span>{t('No answer')}</span>}
          <span className={styles.used} title={used}>
            {row.fault ? `${row.fault}. ` : ''}
            {used}
          </span>
          <span className={styles.time}>{formatMs(row.elapsedMs)}</span>
        </>
      )}
    </div>
  );
}
