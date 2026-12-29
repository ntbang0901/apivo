import clsx from 'clsx';
import type { Look } from '@/engine/api';
import { inkOn } from '@/styles/look';
import styles from './WorkspaceMark.module.css';

interface Props {
  name: string;
  look: Look | null;
  size?: 'sm' | 'md';
}

/** The square with the first letter of the name, filled with the workspace's own color. */
export function WorkspaceMark({ name, look, size = 'sm' }: Props) {
  const accent = look?.accent;
  const [letter = '?'] = name.trim();
  return (
    <span
      aria-hidden
      className={clsx(styles.mark, styles[size])}
      style={accent ? { background: accent, color: inkOn(accent) } : undefined}
    >
      {letter.toUpperCase()}
    </span>
  );
}
