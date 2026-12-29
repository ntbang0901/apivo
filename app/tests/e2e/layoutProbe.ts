/**
 * Checks layout in the page: nothing overflows its box, no two clickable things overlap, no text is cut
 * without an ellipsis, the page does not scroll sideways. Returns a description of each fault.
 */
export function probeLayout(): string[] {
  const found = new Set<string>();
  const name = (element: Element) => {
    const label = element.getAttribute('aria-label') ?? element.textContent ?? '';
    const kind = [...element.classList].join('.').slice(0, 40) || element.tagName.toLowerCase();
    return `${kind} "${label.trim().slice(0, 24)}"`;
  };
  const isShown = (element: Element) => {
    const box = element.getBoundingClientRect();
    return box.width > 0 && box.height > 0 && element.checkVisibility({ visibilityProperty: true });
  };
  /** The really visible part, after subtracting what ancestors clip. */
  const seen = (element: Element) => {
    let { left, right, top, bottom } = element.getBoundingClientRect();
    for (let at = element.parentElement; at; at = at.parentElement) {
      const style = getComputedStyle(at);
      if (style.overflowX === 'visible' && style.overflowY === 'visible') continue;
      const box = at.getBoundingClientRect();
      [left, right] = [Math.max(left, box.left), Math.min(right, box.right)];
      [top, bottom] = [Math.max(top, box.top), Math.min(bottom, box.bottom)];
    }
    return { left, right, top, bottom };
  };
  /** The nearest ancestor clipping or scrolling horizontally, below the pane. */
  const clipper = (element: Element, pane: Element) => {
    for (let at = element.parentElement; at && at !== pane; at = at.parentElement) {
      if (getComputedStyle(at).overflowX !== 'visible') return at;
    }
    return null;
  };

  const panes = [
    ...document.querySelectorAll(
      'header[data-tauri-drag-region], [data-testid="sidebar"], [data-tabset], aside, footer',
    ),
  ].filter(isShown);
  for (const pane of panes) {
    const room = pane.getBoundingClientRect();
    if (room.right > window.innerWidth + 1 || room.left < -1) {
      found.add(`khung ra ngoài cửa sổ: ${name(pane)}`);
    }
    const all = [...pane.querySelectorAll('button, input, textarea, span, h2, h3, svg, label, p')];
    for (const element of all) {
      // Editor text scrolls itself, and so does the tab row.
      if (element.closest('.cm-editor, [data-tab-list], .sr-only, [role="tree"]')) continue;
      if (!isShown(element) || clipper(element, pane)) continue;
      const box = element.getBoundingClientRect();
      if (box.right > room.right + 1 || box.left < room.left - 1) {
        found.add(`tràn khỏi khung: ${name(element)}`);
      }
    }
    for (const element of pane.querySelectorAll<HTMLElement>('button, span, h2, h3, label, a')) {
      if (!isShown(element) || element.closest('.cm-editor, .sr-only')) continue;
      const style = getComputedStyle(element);
      const hides = style.overflowX === 'hidden' || style.overflowX === 'clip';
      const fades = element.closest('[data-narrow], [data-cut]') !== null;
      if (hides && !fades && style.textOverflow !== 'ellipsis') {
        if (element.scrollWidth > element.clientWidth + 1) found.add(`cụt chữ: ${name(element)}`);
      }
    }
    const pressable = [...pane.querySelectorAll('button, input, textarea, [role="tab"]')].filter(
      (element) => isShown(element) && !element.closest('.cm-editor, [role="tree"]'),
    );
    for (const [at, first] of pressable.entries()) {
      for (const other of pressable.slice(at + 1)) {
        if (first.contains(other) || other.contains(first)) continue;
        // A tab scrolled out of the list under buttons is normal, so only judge the visible part.
        const [a, b] = [seen(first), seen(other)];
        const across = Math.min(a.right, b.right) - Math.max(a.left, b.left);
        const down = Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top);
        if (across > 2 && down > 2) found.add(`đè nhau: ${name(first)} và ${name(other)}`);
      }
    }
  }
  const page = document.documentElement;
  if (page.scrollWidth > page.clientWidth + 1) found.add('cả trang cuộn ngang');
  return [...found];
}
