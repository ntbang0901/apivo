import { Popover as Base } from '@base-ui/react/popover';
import { type ReactElement, type ReactNode, useRef, useState } from 'react';
import styles from './HoverCard.module.css';

interface Props {
  /** Tên của thẻ, cho trình đọc màn hình. */
  label: string;
  /** Nút mà thẻ này nói thêm về. */
  children: ReactElement;
  /** Dạng hàm nhận `close`, để nút trong thẻ đưa người dùng đi chỗ khác thì thẻ không che lại. */
  content: ReactNode | ((close: () => void) => ReactNode);
}

/**
 * Thẻ mở khi rê chuột, khi phím Tab đi tới, hoặc khi bấm. Khác `Tooltip` ở chỗ chữ trong thẻ chép
 * được và nút trong thẻ bấm được.
 */
export function HoverCard({ label, children, content }: Props) {
  const [open, setOpen] = useState(false);
  // Con trỏ tới nút vì vừa đóng thẻ hay vì đang bấm chuột thì không mở: lần đầu là mở lại thứ vừa
  // đóng, lần sau là chính cú bấm ấy đóng nó đi.
  const isQuiet = useRef(false);
  const close = () => {
    isQuiet.current = true;
    setOpen(false);
  };
  return (
    <Base.Root
      open={open}
      onOpenChange={(next, { reason }) => {
        isQuiet.current = reason === 'escape-key';
        setOpen(next);
      }}
    >
      <Base.Trigger
        openOnHover
        delay={250}
        closeDelay={150}
        render={children as ReactElement<Record<string, unknown>>}
        onPointerDown={() => {
          isQuiet.current = true;
        }}
        onClick={() => {
          isQuiet.current = false;
        }}
        onFocus={({ currentTarget }) => {
          if (!isQuiet.current && currentTarget.matches(':focus-visible')) setOpen(true);
          isQuiet.current = false;
        }}
      />
      <Base.Portal>
        <Base.Positioner side="bottom" align="end" sideOffset={6} className={styles.positioner}>
          <Base.Popup aria-label={label} initialFocus={false} className={styles.popup}>
            {typeof content === 'function' ? content(close) : content}
          </Base.Popup>
        </Base.Positioner>
      </Base.Portal>
    </Base.Root>
  );
}
