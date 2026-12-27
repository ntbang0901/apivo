import type { LucideIcon } from 'lucide-react';
import type { ReactNode } from 'react';
import styles from './BodyBar.module.css';

interface Props {
  icon: LucideIcon;
  pressed: boolean;
  onClick: () => void;
  children: ReactNode;
  /** Nút đổi cả phần đang xem, nên bấm xong thì con trỏ phải sang nút cùng loại ở hàng mới. */
  isView?: boolean;
}

/** Nút bật tắt một cách xem. Hàng hẹp thì còn biểu tượng, tên vẫn đọc được. */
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
