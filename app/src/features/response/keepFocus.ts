import { type FocusEvent, useLayoutEffect, useRef } from 'react';

const isVisible = (one: HTMLElement) => one.getClientRects().length > 0;

/**
 * When what is focused disappears with the old content (clearing, reviewing, cancelling), focus moves to the
 * first row of the new content, so keyboard users need not Tab from the top.
 */
export function useKeepFocus() {
  const pane = useRef<HTMLDivElement>(null);
  const last = useRef<Element | null>(null);
  useLayoutEffect(() => {
    const lost = last.current;
    const box = pane.current;
    if (!lost || lost.isConnected || !box) return;
    last.current = null;
    if (document.activeElement !== document.body) return;
    const find = (what: string) => [...box.querySelectorAll<HTMLElement>(what)].find(isVisible);
    const next =
      (lost.hasAttribute('data-view-toggle') && find('[data-view-toggle]')) ||
      find('[role=tab][aria-selected=true], [data-response-row] button');
    next?.focus({ preventScroll: true });
  });
  return {
    ref: pane,
    onFocus: ({ target }: FocusEvent) => {
      last.current = target;
    },
    // Removing an element from the page can also report it losing focus, which is not the user leaving.
    onBlur: ({ target, relatedTarget }: FocusEvent) => {
      if (relatedTarget || target.isConnected) last.current = null;
    },
  };
}
