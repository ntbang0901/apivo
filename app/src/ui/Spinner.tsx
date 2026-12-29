// Three kinds of waiting, chosen by what is awaited:
// - `Spinner` and `BusyLine`: one job inside a button or line.
// - `Skeleton`: content about to appear with a known shape, like a list or response.
// - `ProgressBar`: work of a whole region whose old content stays viewable, like sending a request.
import clsx from 'clsx';
import type { ReactNode } from 'react';
import { useSlow } from './delay';
import styles from './Spinner.module.css';

interface Props {
  size?: number;
  /** The caller already waited long enough; show at once. */
  instant?: boolean;
}

export function Spinner({ size = 15, instant }: Props) {
  return (
    <span
      className={clsx(styles.spinner, !instant && styles.later)}
      style={{ width: size, height: size }}
      data-waiting="spinner"
      aria-hidden
    />
  );
}

interface LineProps {
  children: ReactNode;
  /** An accompanying button, for example Stop. */
  actions?: ReactNode;
  size?: number;
  className?: string | undefined;
}

/** One line saying what is happening. Screen readers hear it as it appears. */
export function BusyLine({ children, actions, size = 15, className }: LineProps) {
  const isSlow = useSlow(true);
  return (
    <span role="status" className={clsx(styles.line, className)}>
      {isSlow && (
        <>
          <Spinner size={size} instant />
          <span className={styles.words}>{children}</span>
          {actions}
        </>
      )}
    </span>
  );
}
