import type { LucideIcon } from 'lucide-react';
import type { ReactNode } from 'react';
import styles from './DropHint.module.css';

interface Props {
  icon: LucideIcon;
  title: string;
  children: ReactNode;
}

/** The words laid over the window while files are dragged. */
export function DropHint({ icon: Icon, title, children }: Props) {
  return (
    <div className={styles.hint}>
      <Icon size={40} strokeWidth={1.5} aria-hidden />
      <strong>{title}</strong>
      <span>{children}</span>
    </div>
  );
}
