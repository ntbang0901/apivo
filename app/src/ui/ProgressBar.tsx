import { useBusy } from './delay';
import styles from './ProgressBar.module.css';

/** Enough for the eye to catch the progress line, even when the server answers at once. */
const SEEN = 500;

/**
 * A progress line at the top edge of its container (which needs `position: relative`). Shown at once so users
 * know the press registered, laid over so nothing moves down. Visual only: the caller must tell screen
 * readers in words what is happening.
 */
export function ProgressBar({ busy }: { busy: boolean }) {
  return useBusy(busy, SEEN, 0) && <div className={styles.bar} data-waiting="bar" aria-hidden />;
}
