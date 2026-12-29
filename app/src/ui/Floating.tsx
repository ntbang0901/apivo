import clsx from 'clsx';
import { type HTMLAttributes, useLayoutEffect, useRef } from 'react';
import styles from './Floating.module.css';

interface Props extends HTMLAttributes<HTMLDivElement> {
  /** Where to hang the panel, in window terms. */
  anchor: () => DOMRect | undefined;
  /** Exactly as wide as what it hangs from. */
  wide?: boolean;
}

const GAP = 4;
const EDGE = 8;

/**
 * A floating panel beside any place, for example the cursor in an input. It is above every other layer yet
 * still a child of whoever draws it, so clicking it is not an outside click for the dialog below.
 */
export function Floating({ anchor, wide = false, className, children, ...rest }: Props) {
  const box = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    box.current?.showPopover?.();
    // `autoFocus` runs while the panel is still hidden, so it does nothing.
    box.current?.querySelector<HTMLElement>('[data-first-focus]')?.focus();
  }, []);
  // Runs after every render, since both the anchor and the panel size change with content.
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
