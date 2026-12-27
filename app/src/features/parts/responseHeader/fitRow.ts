import { type RefObject, useLayoutEffect } from 'react';

/** Nấc cuối cùng một thứ trên hàng còn có thể bị bớt. */
const LEVELS = 10;
/** Từ nấc này các mục gom thành một nút. */
const COLLAPSE = 3;

/**
 * Bớt chữ trên một hàng cho tới khi vừa. Phần tử mang `data-shed="n"` ẩn từ nấc `n`, theo thứ tự đó;
 * từ nấc gom mục thì hàng mang `data-collapsed`.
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

/** Đo lại khi hàng đổi bề ngang hoặc chữ trên hàng đổi. */
export function useFitRow(ref: RefObject<HTMLElement | null>): void {
  useLayoutEffect(() => {
    const row = ref.current;
    if (!row) return;
    const fit = () => fitRow(row);
    const sizes = new ResizeObserver(fit);
    sizes.observe(row);
    // Chỉ nghe chữ và phần tử thêm bớt, vì chính việc bớt chữ đổi thuộc tính.
    const content = new MutationObserver(fit);
    content.observe(row, { childList: true, characterData: true, subtree: true });
    fit();
    return () => {
      sizes.disconnect();
      content.disconnect();
    };
  }, [ref]);
}
