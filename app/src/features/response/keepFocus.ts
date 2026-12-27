import { type FocusEvent, useLayoutEffect, useRef } from 'react';

const isVisible = (one: HTMLElement) => one.getClientRects().length > 0;

/**
 * Thứ đang được chọn biến mất cùng nội dung cũ (xóa response, xem lại, ngừng gửi) thì con trỏ sang hàng
 * đầu của nội dung mới, để người đi bằng phím không phải Tab lại từ đầu cửa sổ.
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
    // Gỡ một phần tử khỏi trang cũng có thể báo là nó mất con trỏ, đó không phải người dùng rời đi.
    onBlur: ({ target, relatedTarget }: FocusEvent) => {
      if (relatedTarget || target.isConnected) last.current = null;
    },
  };
}
