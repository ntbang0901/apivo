/** Where focus was before entering the terminal. */
let cameFrom: Element | null = null;

export function rememberFocus(): void {
  cameFrom = document.activeElement;
}

/** If the terminal disappears while holding focus, it goes back there. */
export function returnFocus(): void {
  if (cameFrom instanceof HTMLElement && cameFrom.isConnected) cameFrom.focus();
  cameFrom = null;
}
