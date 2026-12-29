/**
 * Moving a tab to another group moves its whole DOM tree, and WebKit resets every scroll position in it
 * without a scroll event. Virtual lists think they are still at the old place, so they stay blank until
 * scrolled. Remember and restore the position, which also tells the list.
 */
export function keepScroll(area: HTMLElement): () => void {
  const places = new Map<Element, { top: number; left: number }>();
  /**
   * The pane is hidden, or just shown and not yet restored. On showing, WebKit reports a scroll to the top
   * before the resize; recording it would forget where the user was.
   */
  const hidden = new WeakSet<Element>();

  const restore = (element: Element) => {
    const place = places.get(element);
    // Setting it while hidden does nothing; on showing, the size change calls again.
    if (!place || element.clientHeight === 0) return;
    // Non-zero means code just scrolled somewhere new and the event has not arrived here; restoring would
    // drag it back.
    if (!element.scrollTop) element.scrollTop = place.top;
    if (!element.scrollLeft) element.scrollLeft = place.left;
    // Even when the position is right: a virtual list reattached before the pane finished showing reads 0,
    // and WebKit then restores the old position silently.
    element.dispatchEvent(new Event('scroll'));
  };
  const shown = new ResizeObserver((entries) => {
    for (const { target } of entries) {
      if (target.clientHeight === 0) hidden.add(target);
      else hidden.delete(target);
      restore(target);
    }
  });
  const moved = new MutationObserver((records) => {
    const added = records.flatMap((record) => [...record.addedNodes]);
    for (const element of places.keys()) {
      if (!element.isConnected) {
        places.delete(element);
        shown.unobserve(element);
      } else if (added.some((node) => node.contains(element))) restore(element);
    }
  });
  const note = ({ target }: Event) => {
    if (!(target instanceof Element) || hidden.has(target)) return;
    if (!places.has(target)) shown.observe(target);
    places.set(target, { top: target.scrollTop, left: target.scrollLeft });
  };

  // Scroll events do not bubble, so catch them on the capture phase.
  area.addEventListener('scroll', note, { capture: true, passive: true });
  moved.observe(area, { childList: true, subtree: true });
  return () => {
    area.removeEventListener('scroll', note, { capture: true });
    moved.disconnect();
    shown.disconnect();
  };
}
