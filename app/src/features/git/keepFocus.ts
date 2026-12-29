import { type FocusEventHandler, type RefObject, useEffect, useRef } from 'react';

interface Kept {
  ref: RefObject<HTMLDivElement | null>;
  tabIndex: number;
  onFocus: FocusEventHandler;
  onBlur: FocusEventHandler;
}

/**
 * The pressed button may disappear along with the work it finished. Focus then has to stay in this panel, or
 * keyboard users are thrown back to the top of the page.
 */
export function useKeptFocus(): Kept {
  const ref = useRef<HTMLDivElement>(null);
  const isInside = useRef(false);
  useEffect(() => {
    if (isInside.current && document.activeElement === document.body) ref.current?.focus();
  });
  return {
    ref,
    tabIndex: -1,
    onFocus: () => {
      isInside.current = true;
    },
    // An element removed from the page does not fire this event, while a button disabled during the run does.
    onBlur: ({ target }) => {
      isInside.current = target instanceof HTMLButtonElement && target.disabled;
    },
  };
}
