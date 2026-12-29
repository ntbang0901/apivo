/** The button unlocks on a later render, usually a frame or two away. */
const FRAMES = 20;

/**
 * Remembers what has the keyboard; call the result when done to give focus back. A button that disables
 * itself while working loses focus in the browser, and the dialog cannot return it either.
 */
export function keepFocus(): () => void {
  const from = document.activeElement;
  const giveBack = (left: number) =>
    requestAnimationFrame(() => {
      const isLost = document.activeElement === document.body;
      if (!isLost || !left || !(from instanceof HTMLElement)) return;
      from.focus();
      giveBack(left - 1);
    });
  return () => void giveBack(FRAMES);
}
