import type { LucideIcon } from 'lucide-react';
import type { MouseEvent, ReactNode } from 'react';
import { Tooltip } from '@/ui/Tooltip';
import styles from './StatusBar.module.css';

interface Props {
  icon?: LucideIcon;
  title: string;
  shortcut?: string | undefined;
  active?: boolean;
  onClick: (event: MouseEvent<HTMLButtonElement>) => void;
  children?: ReactNode;
}

export function StatusButton({ icon: Icon, title, shortcut, active, onClick, children }: Props) {
  return (
    <Tooltip content={title} shortcut={shortcut} side="top">
      <button
        type="button"
        className={styles.item}
        aria-label={children ? undefined : title}
        aria-pressed={active}
        onClick={onClick}
      >
        {Icon && <Icon size={14} strokeWidth={1.2} absoluteStrokeWidth aria-hidden />}
        {children}
      </button>
    </Tooltip>
  );
}
