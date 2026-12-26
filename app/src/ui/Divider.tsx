import clsx from 'clsx';
import { Separator } from 'react-resizable-panels';
import styles from './Divider.module.css';

interface Props {
  /** Đọc cho người dùng trình đọc màn hình. */
  label?: string;
  hidden?: boolean;
  /** Bấm đúp. Thiếu thì thư viện tự trả khung về cỡ ban đầu của nó. */
  onReset?: () => void;
}

/** Nét kẻ kéo được giữa hai khung. */
export function Divider({ label, hidden = false, onReset }: Props) {
  return (
    <Separator
      aria-label={label}
      className={clsx(styles.divider, hidden && styles.hidden)}
      disableDoubleClick={onReset !== undefined}
      onDoubleClick={onReset}
    />
  );
}
