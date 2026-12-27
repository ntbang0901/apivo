import { type MouseEvent, type ReactNode, useEffect, useRef, useState } from 'react';
import type { VisibleVariable } from '@/engine/api';
import { VariableCard } from './VariableCard';

const HOVER_DELAY = 300;

interface Opened {
  name: string;
  place: HTMLElement;
  editNow: boolean;
}

interface CardControl {
  /** Gọi khi chuột đi trên chữ. */
  hover: (event: MouseEvent) => void;
  /** Gọi khi chuột rời ô. */
  leave: () => void;
  open: (place: HTMLElement, editNow: boolean) => void;
  card: ReactNode;
}

/**
 * Thẻ của biến cho một ô nhập. `marksIn` trả về phần tử chứa các chữ `{{biến}}` đã tô màu; mỗi chữ
 * mang `data-variable`.
 */
export function useVariableCard(
  marksIn: () => HTMLElement | null,
  variables: VisibleVariable[] | undefined,
): CardControl {
  const [opened, setOpened] = useState<Opened | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  useEffect(() => () => clearTimeout(timer.current), []);
  /** Mở bằng phím thì đóng xong con trỏ về lại chỗ đang gõ. */
  const before = useRef<HTMLElement | null>(null);
  const open = (place: HTMLElement, editNow: boolean) => {
    before.current = document.activeElement as HTMLElement | null;
    setOpened({ name: place.dataset.variable ?? '', place, editNow });
  };
  const close = () => {
    const at = document.activeElement;
    // Đi ra bằng phím Tab thì con trỏ đã ở chỗ mới, đừng kéo nó về.
    const isInside = !at || at === document.body || at.closest('[popover]') !== null;
    if (opened?.editNow && isInside) before.current?.focus();
    setOpened(null);
  };
  /** Chữ biến đang nằm dưới chuột. */
  const under = useRef<HTMLElement | null>(null);
  const mark = (chip: HTMLElement | null) => {
    if (under.current === chip) return;
    under.current?.removeAttribute('data-hover');
    under.current = chip;
    // Lớp chữ nằm dưới ô gõ nên `:hover` không tới được. CodeMirror thì tự nhận `:hover`, và vẽ
    // lại những phần tử bị sửa từ ngoài.
    if (chip && !chip.closest('.cm-content')) chip.setAttribute('data-hover', '');
  };
  const hover = ({ clientX, clientY, buttons }: MouseEvent) => {
    clearTimeout(timer.current);
    // Đang gõ trong một thẻ thì rê chuột qua biến khác không được làm mất chữ.
    if (buttons || !variables || document.activeElement?.closest('[popover]')) return mark(null);
    // Lớp chữ màu có thể nằm dưới ô nhập nên phải tự dò xem chuột đang ở trên biến nào.
    const found = document
      .elementsFromPoint?.(clientX, clientY)
      .map((one) => one.closest<HTMLElement>('[data-variable], [data-from]'))
      .find((one) => one !== null);
    const chip = found && marksIn()?.contains(found) ? found : null;
    mark(chip);
    const name = chip?.dataset.variable;
    if (!chip || name === undefined) return;
    timer.current = setTimeout(() => {
      setOpened((now) => (now?.place === chip ? now : { name, place: chip, editNow: false }));
    }, HOVER_DELAY);
  };
  const leave = () => {
    clearTimeout(timer.current);
    mark(null);
  };
  const card = opened && variables && (
    <VariableCard key={opened.name} {...opened} variables={variables} onClose={close} />
  );
  return { hover, leave, open, card };
}
