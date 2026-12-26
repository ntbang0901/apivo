import { useEffect, useRef } from 'react';

const LEAVE_DELAY = 220;

/**
 * Đóng khi chuột rời cả biến lẫn thẻ, trừ lúc người dùng đang gõ trong thẻ. `onPress` là khi họ bấm
 * sang chỗ khác.
 */
export function useLeave(
  places: (HTMLElement | { current: HTMLElement | null })[],
  onLeave: () => void,
  onPress = onLeave,
) {
  const latest = useRef({ places, onLeave, onPress });
  latest.current = { places, onLeave, onPress };
  useEffect(() => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    const elements = () =>
      latest.current.places.map((place) => ('current' in place ? place.current : place));
    const follow = ({ clientX, clientY }: PointerEvent) => {
      const near = elements().some((element) => {
        const box = element?.closest('[popover]') ?? element;
        const { left, right, top, bottom } = box?.getBoundingClientRect() ?? new DOMRect();
        return (
          clientX >= left - 4 && clientX <= right + 4 && clientY >= top - 6 && clientY <= bottom + 6
        );
      });
      const typing = elements().some((element) => element?.contains(document.activeElement));
      if (near || typing) {
        clearTimeout(timer);
        timer = undefined;
      } else {
        timer ??= setTimeout(() => latest.current.onLeave(), LEAVE_DELAY);
      }
    };
    const press = ({ target }: PointerEvent) => {
      const inside = elements().some((element) =>
        (element?.closest('[popover]') ?? element)?.contains(target as Node),
      );
      if (!inside) latest.current.onPress();
    };
    document.addEventListener('pointermove', follow);
    document.addEventListener('pointerdown', press, true);
    return () => {
      clearTimeout(timer);
      document.removeEventListener('pointermove', follow);
      document.removeEventListener('pointerdown', press, true);
    };
  }, []);
}
