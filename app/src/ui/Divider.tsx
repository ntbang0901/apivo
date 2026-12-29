import clsx from 'clsx';
import type { KeyboardEvent } from 'react';
import { Separator } from 'react-resizable-panels';
import styles from './Divider.module.css';

interface Props {
  /** Read to screen reader users. */
  label?: string;
  hidden?: boolean;
  /** Double click. Without it the library puts the panel back to its initial size. */
  onReset?: () => void;
  /**
   * Arrow keys resize by this many pixels: positive is right or down. Without it the library resizes by
   * percentage.
   */
  onNudge?: (by: number) => void;
}

/** Each arrow press. */
const STEP = 16;

/** The draggable divider between two panels. */
export function Divider({ label, hidden = false, onReset, onNudge }: Props) {
  // Caught on the capture phase and prevented, so the library does not do it again.
  const onKeyDownCapture = (event: KeyboardEvent<HTMLElement>) => {
    const isAcross = event.currentTarget.getAttribute('aria-orientation') === 'vertical';
    const [back, forward] = isAcross ? ['ArrowLeft', 'ArrowRight'] : ['ArrowUp', 'ArrowDown'];
    if (event.key === 'Enter' && onReset) onReset();
    else if (onNudge && (event.key === back || event.key === forward)) {
      onNudge(event.key === back ? -STEP : STEP);
    } else return;
    event.preventDefault();
  };
  return (
    <Separator
      aria-label={label}
      className={clsx(styles.divider, hidden && styles.hidden)}
      disableDoubleClick={onReset !== undefined}
      onDoubleClick={onReset}
      onKeyDownCapture={onKeyDownCapture}
    />
  );
}
