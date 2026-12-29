import { type RefObject, useLayoutEffect } from 'react';

/** The last step at which something on the row can still be dropped. */
const LEVELS = 10;
/** From this step the sections collapse into one button. */
const COLLAPSE = 3;

/**
 * Drops text on a row until it fits. An element with `data-shed="n"` hides from step `n`, in that order; from
 * the collapse step the row carries `data-collapsed`.
 */
export function fitRow(row: HTMLElement): void {
  for (const gone of row.querySelectorAll('[data-gone]')) gone.removeAttribute('data-gone');
  row.removeAttribute('data-collapsed');
  for (let level = 1; level <= LEVELS && row.scrollWidth > row.clientWidth; level++) {
    for (const one of row.querySelectorAll(`[data-shed="${level}"]`))
      one.setAttribute('data-gone', '');
    if (level === COLLAPSE) row.setAttribute('data-collapsed', '');
  }
}

/** Measures again when the row's width or its text changes. */
export function useFitRow(ref: RefObject<HTMLElement | null>): void {
  useLayoutEffect(() => {
    const row = ref.current;
    if (!row) return;
    const fit = () => fitRow(row);
    const sizes = new ResizeObserver(fit);
    sizes.observe(row);
    // Listens only for text and element changes, because dropping text itself changes attributes.
    const content = new MutationObserver(fit);
    content.observe(row, { childList: true, characterData: true, subtree: true });
    fit();
    return () => {
      sizes.disconnect();
      content.disconnect();
    };
  }, [ref]);
}
