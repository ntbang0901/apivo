import { type ReactNode, useEffect, useRef } from 'react';
import { useTabs } from '@/state/tabs';
import { isDialogOpen } from '@/ui/dialogs';
import { type Side, showArea } from './areas';
import styles from './FloatingSide.module.css';
import { focusEditor, REGIONS } from './regions';
import { sizeOf } from './sizes';

interface Props {
  side: Side;
  /** Nằm ở mép phải của cửa sổ. */
  right: boolean;
  children: ReactNode;
}

/** Khung bên cạnh lúc cửa sổ hẹp: nằm đè lên, bấm ra ngoài hoặc bấm Esc là cất đi. */
export function FloatingSide({ side, right, children }: Props) {
  const box = useRef<HTMLDivElement>(null);
  const active = useTabs((state) => state.active);
  const first = useRef(active);
  useEffect(() => {
    // Chọn được thứ cần mở rồi thì phải thấy nó. Khung phải thì nói về tab đang mở nên ở lại.
    if (side === 'sidebar' && active !== first.current) showArea(side, null);
    first.current = active;
  }, [side, active]);
  useEffect(() => {
    const element = box.current;
    const close = () => showArea(side, null);
    const press = ({ target }: PointerEvent) => {
      const outside = (target as Element).closest(REGIONS);
      // Menu và hộp thoại mở từ khung này nằm ở chỗ khác trong trang, bấm vào đó không phải là đi.
      if (outside && !element?.contains(target as Node)) close();
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== 'Escape' || event.defaultPrevented || event.isComposing) return;
      // Khung đang che phần soạn, nên Esc đóng nó dù phím còn ở nút vừa mở nó hay ở chỗ bị che. Menu
      // và hộp thoại nằm ngoài các vùng này thì tự nhận Esc của chúng.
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
