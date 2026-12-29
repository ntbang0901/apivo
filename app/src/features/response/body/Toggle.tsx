import type { LucideIcon } from 'lucide-react';
import type { ReactNode } from 'react';
import styles from './BodyBar.module.css';

interface Props {
  icon: LucideIcon;
  pressed: boolean;
  onClick: () => void;
  children: ReactNode;
  /** The button replaces the whole view, so after pressing, focus moves to the same button on the new row. */
  isView?: boolean;
}

/** A toggle for one view. In a narrow row only the icon shows, the name still readable. */
export function Toggle({ icon: Icon, pressed, onClick, children, isView }: Props) {
  return (
    <button
      type="button"
      className={styles.toggle}
      aria-pressed={pressed}
      data-view-toggle={isView}
      onClick={onClick}
    >
      <Icon size={14} strokeWidth={1.2} absoluteStrokeWidth aria-hidden />
      <span className={styles.words} data-shed="1">
        {children}
      </span>
    </button>
  );
}
