import clsx from 'clsx';
import styles from './PathText.module.css';

/** Narrow spots cut the start, since the end of a path tells two folders apart. */
export function PathText({ path, className }: { path: string; className?: string | undefined }) {
  return (
    <span className={clsx(styles.path, className)} title={path}>
      <bdi dir="ltr">{path}</bdi>
    </span>
  );
}
