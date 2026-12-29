const FIELDS = 'input, textarea, [contenteditable=""], [contenteditable="true"]';

/**
 * WebKit's built-in context menu is made for web pages: its "Reload" only loses your place. Keep it where
 * text is typed and while text is selected, where it has Cut, Copy and Paste.
 */
export function keepWebMenuAway(): void {
  document.addEventListener('contextmenu', (event) => {
    const isField = event.target instanceof Element && event.target.closest(FIELDS) !== null;
    if (!isField && (getSelection()?.isCollapsed ?? true)) event.preventDefault();
  });
}
