import { useEffect, useRef } from 'react';

const LEAVE_DELAY = 220;

/**
 * Closes when the mouse leaves both the variable and the card, unless the user is typing in the card.
 * `onPress` is when they click elsewhere or Tab out of the card.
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
    const isInside = (target: EventTarget | null) =>
      elements().some((element) =>
        (element?.closest('[popover]') ?? element)?.contains(target as Node | null),
      );
    const press = ({ target }: PointerEvent) => {
      if (!isInside(target)) latest.current.onPress();
    };
    const move = ({ target, relatedTarget }: FocusEvent) => {
      if (relatedTarget && isInside(relatedTarget) && !isInside(target)) latest.current.onPress();
    };
    document.addEventListener('pointermove', follow);
    document.addEventListener('pointerdown', press, true);
    document.addEventListener('focusin', move);
    return () => {
      clearTimeout(timer);
      document.removeEventListener('pointermove', follow);
      document.removeEventListener('pointerdown', press, true);
      document.removeEventListener('focusin', move);
    };
  }, []);
}
