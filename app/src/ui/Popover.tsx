import { Popover as Base } from '@base-ui/react/popover';
import clsx from 'clsx';
import type { ReactElement, ReactNode } from 'react';
import styles from './Popover.module.css';

interface Props {
  title: string;
  /** Tên chỉ đọc cho trình đọc màn hình, và nội dung tự lo lề. */
  bare?: boolean;
  /** Rộng theo nội dung thay vì cỡ chung. */
  wide?: boolean;
  /** Nút mở khung. */
  trigger: ReactElement;
  children: ReactNode;
  align?: 'start' | 'center' | 'end';
  /** Chỉ cần khi có nơi khác cũng mở được khung này, ví dụ một phím tắt. */
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
}

/** Khung nhỏ treo dưới một nút, cho vài lựa chọn có hiệu lực ngay mà không che mất thứ đang xem. */
export function Popover({
  title,
  bare = false,
  wide = false,
  trigger,
  children,
  align = 'end',
  ...control
}: Props) {
  return (
    <Base.Root {...control}>
      <Base.Trigger render={trigger as ReactElement<Record<string, unknown>>} />
      <Base.Portal>
        <Base.Positioner className={styles.positioner} sideOffset={4} align={align}>
          <Base.Popup className={clsx(styles.popup, bare && styles.bare, wide && styles.wide)}>
            <Base.Title className={bare ? 'sr-only' : styles.title}>{title}</Base.Title>
            {children}
          </Base.Popup>
        </Base.Positioner>
      </Base.Portal>
    </Base.Root>
  );
}
