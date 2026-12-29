import type { ChangeAction, HistoryAction } from '@/engine/api';
import styles from './changes.module.css';
import { LOOKS } from './describe';

/** An icon saying what was done: different shapes, so color is not needed to tell them apart. */
export function ActionMark({ action }: { action: ChangeAction | HistoryAction }) {
  const { icon: Icon, label, tone } = LOOKS[action];
  return (
    <span className={styles.mark} data-tone={tone} title={label()}>
      <Icon size={13} aria-hidden />
      <span className="sr-only">{label()}</span>
    </span>
  );
}
