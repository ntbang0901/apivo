import clsx from 'clsx';
import type { KeyboardEvent } from 'react';
import { Separator } from 'react-resizable-panels';
import styles from './Divider.module.css';

interface Props {
  /** Đọc cho người dùng trình đọc màn hình. */
  label?: string;
  hidden?: boolean;
  /** Bấm đúp. Thiếu thì thư viện tự trả khung về cỡ ban đầu của nó. */
  onReset?: () => void;
  /**
   * Phím mũi tên đổi cỡ thêm ngần này pixel: dương là sang phải hoặc xuống. Thiếu thì thư viện tự đổi
   * theo phần trăm.
   */
  onNudge?: (by: number) => void;
}

/** Mỗi lần bấm mũi tên. */
const STEP = 16;

/** Nét kẻ kéo được giữa hai khung. */
export function Divider({ label, hidden = false, onReset, onNudge }: Props) {
  // Bắt ở lượt đi xuống và chặn mặc định, thì thư viện không làm thêm lần nữa.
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
