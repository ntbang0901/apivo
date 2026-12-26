import { type MouseEvent, type ReactNode, useEffect, useRef, useState } from 'react';
import type { VisibleVariable } from '@/engine/api';
import { VariableCard } from './VariableCard';

const HOVER_DELAY = 350;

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
  const hover = ({ clientX, clientY, buttons }: MouseEvent) => {
    clearTimeout(timer.current);
    // Đang gõ trong một thẻ thì rê chuột qua biến khác không được làm mất chữ.
    if (buttons || !variables || document.activeElement?.closest('[popover]')) return;
    timer.current = setTimeout(() => {
      // Lớp chữ màu có thể nằm dưới ô nhập nên phải tự dò xem chuột đang ở trên biến nào.
      const place = document
        .elementsFromPoint?.(clientX, clientY)
        .map((one) => one.closest<HTMLElement>('[data-variable]'))
        .find((one) => one !== null);
      if (place && marksIn()?.contains(place)) {
        setOpened((now) =>
          now?.place === place
            ? now
            : { name: place.dataset.variable ?? '', place, editNow: false },
        );
      }
    }, HOVER_DELAY);
  };
  const card = opened && variables && (
    <VariableCard key={opened.name} {...opened} variables={variables} onClose={close} />
  );
  return { hover, leave: () => clearTimeout(timer.current), open, card };
}
