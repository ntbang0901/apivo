import clsx from 'clsx';
import styles from './PathText.module.css';

/** Chỗ hẹp thì cắt ở đầu, vì phần cuối của đường dẫn mới phân biệt được hai thư mục. */
export function PathText({ path, className }: { path: string; className?: string | undefined }) {
  return (
    <span className={clsx(styles.path, className)} title={path}>
      <bdi dir="ltr">{path}</bdi>
    </span>
  );
}
