/** Chỗ con trỏ đứng trước khi vào terminal. */
let cameFrom: Element | null = null;

export function rememberFocus(): void {
  cameFrom = document.activeElement;
}

/** Terminal biến mất lúc đang giữ con trỏ thì con trỏ về lại chỗ cũ. */
export function returnFocus(): void {
  if (cameFrom instanceof HTMLElement && cameFrom.isConnected) cameFrom.focus();
  cameFrom = null;
}
