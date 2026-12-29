import { type ReactNode, useEffect, useRef } from 'react';
import { useTabs } from '@/state/tabs';
import { isDialogOpen } from '@/ui/dialogs';
import { type Side, showArea } from './areas';
import styles from './FloatingSide.module.css';
import { focusEditor, REGIONS } from './regions';
import { sizeOf } from './sizes';

interface Props {
  side: Side;
  /** At the right edge of the window. */
  right: boolean;
  children: ReactNode;
}

/** The side panel when the window is narrow: overlays, and is put away by clicking outside or Esc. */
export function FloatingSide({ side, right, children }: Props) {
  const box = useRef<HTMLDivElement>(null);
  const active = useTabs((state) => state.active);
  const first = useRef(active);
  useEffect(() => {
    // Once you picked what to open you need to see it. The right panel talks about the open tab so it stays.
    if (side === 'sidebar' && active !== first.current) showArea(side, null);
    first.current = active;
  }, [side, active]);
  useEffect(() => {
    const element = box.current;
    const close = () => showArea(side, null);
    const press = ({ target }: PointerEvent) => {
      const outside = (target as Element).closest(REGIONS);
      // Menus and dialogs opened from this panel sit elsewhere in the page; clicking them is not leaving.
      if (outside && !element?.contains(target as Node)) close();
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== 'Escape' || event.defaultPrevented || event.isComposing) return;
      // The panel covers the editor, so Esc closes it even with focus on the button that opened it or in the
      // covered part. Menus and dialogs outside these regions take their own Esc.
      const { target } = event;
      const isHere = target === document.body || (target as Element).closest(REGIONS) !== null;
      if (!isHere || isDialogOpen()) return;
      if (event.target instanceof HTMLInputElement && event.target.value) return;
      event.preventDefault();
      close();
      focusEditor();
    };
    document.addEventListener('pointerdown', press);
    document.addEventListener('keydown', onKeyDown);
    return () => {
      document.removeEventListener('pointerdown', press);
      document.removeEventListener('keydown', onKeyDown);
    };
  }, [side]);
  return (
    <div
      ref={box}
      data-floating={right ? 'right' : 'left'}
      className={styles.floating}
      style={{ width: sizeOf(side === 'sidebar' ? 'sidebar' : 'side-panel') }}
    >
      {children}
    </div>
  );
}
