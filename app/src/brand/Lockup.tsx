import clsx from 'clsx';
import styles from './Lockup.module.css';
import { Mark } from './Mark';
import { APP_NAME, STAGE } from './name';

/** The mark standing beside the name. */
export function Lockup({ size = 40, className }: { size?: number; className?: string }) {
  return (
    <span className={clsx(styles.lockup, className)}>
      <Mark size={size} />
      <span className={styles.name} style={{ fontSize: Math.round(size * 0.6) }}>
        {APP_NAME}
      </span>
      <span className={styles.stage}>{STAGE}</span>
    </span>
  );
}
