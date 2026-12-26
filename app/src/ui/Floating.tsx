import clsx from 'clsx';
import { type HTMLAttributes, useLayoutEffect, useRef } from 'react';
import styles from './Floating.module.css';

interface Props extends HTMLAttributes<HTMLDivElement> {
  /** Chỗ để treo khung vào, tính theo cửa sổ. */
  anchor: () => DOMRect | undefined;
  /** Rộng đúng bằng chỗ treo. */
  wide?: boolean;
}

const GAP = 4;
const EDGE = 8;

/**
 * Khung nổi treo cạnh một chỗ bất kỳ, ví dụ con trỏ trong ô nhập. Nó nằm trên mọi lớp khác nhưng
 * vẫn là con của nơi vẽ nó, nên bấm vào đây không bị hộp thoại bên dưới coi là bấm ra ngoài.
 */
export function Floating({ anchor, wide = false, className, children, ...rest }: Props) {
  const box = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    box.current?.showPopover?.();
    // `autoFocus` chạy lúc khung còn ẩn nên không có tác dụng.
    box.current?.querySelector<HTMLElement>('[data-first-focus]')?.focus();
  }, []);
  // Chạy sau mỗi lần vẽ, vì chỗ treo và cỡ của khung đều đổi theo nội dung.
  useLayoutEffect(() => {
    const at = anchor();
    if (!box.current || !at) return;
    if (wide) box.current.style.width = `${at.width}px`;
    const { width, height } = box.current.getBoundingClientRect();
    const fitsBelow = at.bottom + GAP + height <= window.innerHeight - EDGE;
    const top = fitsBelow || at.top < height + GAP ? at.bottom + GAP : at.top - GAP - height;
    const left = Math.max(EDGE, Math.min(at.left, window.innerWidth - width - EDGE));
    box.current.style.top = `${Math.round(top)}px`;
    box.current.style.left = `${Math.round(left)}px`;
  });
  return (
    <div ref={box} popover="manual" className={clsx(styles.floating, className)} {...rest}>
      {children}
    </div>
  );
}
