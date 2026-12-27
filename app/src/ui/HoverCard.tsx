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
 * Thẻ mở khi rê chuột, khi phím Tab đi tới, hoặc khi bấm. Bấm thì thẻ được giữ lại tới khi bấm lần
 * nữa, bấm ra ngoài hay Esc; bấm bằng bàn phím thì con trỏ vào trong thẻ. Khác `Tooltip` ở chỗ chữ
 * trong thẻ chép được và nút trong thẻ bấm được.
 */
export function HoverCard({ label, children, content }: Props) {
  const [open, setOpen] = useState(false);
  const isHeld = useRef(false);
  // Con trỏ tới nút vì vừa đóng thẻ hay vì đang bấm chuột thì không mở: lần đầu là mở lại thứ vừa
  // đóng, lần sau là chính cú bấm ấy đóng nó đi.
  const isQuiet = useRef(false);
  const popup = useRef<HTMLDivElement>(null);
  const hide = () => {
    isHeld.current = false;
    setOpen(false);
  };
  const close = () => {
    isQuiet.current = true;
    hide();
  };
  return (
    <Base.Root
      open={open}
      onOpenChange={(next, { reason }) => {
        if (reason === 'trigger-press') {
          if (open && isHeld.current) return hide();
          isHeld.current = true;
          setOpen(true);
          return;
        }
        // Đang đi phím trong thẻ mà chuột lướt qua nút thì đóng thẻ là mất chỗ con trỏ đang đứng.
        const isInUse = isHeld.current || popup.current?.querySelector(':focus-visible') != null;
        if (!next && isInUse && reason === 'trigger-hover') return;
        isQuiet.current = reason === 'escape-key';
        if (next) setOpen(true);
        else hide();
      }}
    >
      <Base.Trigger
        openOnHover
        delay={220}
        closeDelay={180}
        render={children as ReactElement<Record<string, unknown>>}
        onPointerDown={() => {
          isQuiet.current = true;
        }}
        onClick={({ detail }) => {
          isQuiet.current = false;
          // Đợi thẻ vẽ xong mới có chỗ để đưa con trỏ vào.
          if (detail === 0) requestAnimationFrame(() => firstControl(popup.current)?.focus());
        }}
        onFocus={({ currentTarget }) => {
          if (!isQuiet.current && currentTarget.matches(':focus-visible')) setOpen(true);
          isQuiet.current = false;
        }}
      />
      <Base.Portal>
        <Base.Positioner side="bottom" align="end" sideOffset={6} className={styles.positioner}>
          <Base.Popup ref={popup} aria-label={label} initialFocus={false} className={styles.popup}>
            {typeof content === 'function' ? content(close) : content}
          </Base.Popup>
        </Base.Positioner>
      </Base.Portal>
    </Base.Root>
  );
}

const firstControl = (box: HTMLElement | null) =>
  box?.querySelector<HTMLElement>('button:not(:disabled), [href], [tabindex="0"]');
