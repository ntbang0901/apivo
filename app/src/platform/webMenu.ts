const FIELDS = 'input, textarea, [contenteditable=""], [contenteditable="true"]';

/**
 * Menu chuột phải có sẵn của WebKit viết cho trang web: mục "Tải lại" ở đó chỉ làm mất chỗ đang đứng.
 * Giữ lại nó ở chỗ gõ chữ và khi đang bôi đen, vì ở đó nó có Cắt, Sao chép và Dán.
 */
export function keepWebMenuAway(): void {
  document.addEventListener('contextmenu', (event) => {
    const isField = event.target instanceof Element && event.target.closest(FIELDS) !== null;
    if (!isField && (getSelection()?.isCollapsed ?? true)) event.preventDefault();
  });
}
