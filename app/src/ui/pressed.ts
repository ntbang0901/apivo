/**
 * The button under the last press. WebKit gives a pressed button no focus, so `activeElement` alone
 * does not tell what opened a dialog.
 */
let pressed: HTMLElement | null = null;

if (typeof document !== 'undefined') {
  const note = ({ target }: Event) => {
    pressed = target instanceof Element ? target.closest<HTMLElement>('button, a[href]') : null;
  };
  document.addEventListener('pointerdown', note, true);
  // What a key opens belongs to the element that has the focus.
  document.addEventListener('keydown', () => (pressed = null), true);
}

/** The element the user is acting on right now. */
export function actingElement(): Element | null {
  const active = document.activeElement;
  return pressed?.isConnected && active?.contains(pressed) ? pressed : active;
}
