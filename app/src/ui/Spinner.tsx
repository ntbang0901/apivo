// Ba kiểu chờ, chọn theo thứ đang đợi:
// - `Spinner` và `BusyLine`: một việc nằm trong một nút hay một dòng.
// - `Skeleton`: nội dung sắp hiện ra và đã biết hình dạng, như danh sách hay response.
// - `ProgressBar`: việc của cả một vùng mà nội dung cũ vẫn xem được, như đang gửi request.
import clsx from 'clsx';
import type { ReactNode } from 'react';
import { useSlow } from './delay';
import styles from './Spinner.module.css';

interface Props {
  size?: number;
  /** Nơi gọi đã tự đợi đủ lâu, hiện ngay. */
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
  /** Nút đi kèm, ví dụ Dừng. */
  actions?: ReactNode;
  size?: number;
  className?: string | undefined;
}

/** Một dòng nói đang làm gì. Trình đọc màn hình nghe được câu đó khi nó hiện ra. */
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
