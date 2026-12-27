import clsx from 'clsx';
import styles from './Lockup.module.css';
import { Mark, type MarkProps } from './Mark';
import { APP_NAME } from './name';

/** Dấu đứng cạnh tên. */
export function Lockup({ size = 40, motion, className }: MarkProps & { className?: string }) {
  return (
    <span className={clsx(styles.lockup, className)}>
      <Mark size={size} {...(motion && { motion })} />
      <span className={styles.name} style={{ fontSize: Math.round(size * 0.6) }}>
        {APP_NAME}
      </span>
    </span>
  );
}
