/**
 * A notice above the page that comes or goes would push what is being read or clicked up or down. Scrolls the
 * page by as much, before the change is painted. Only at the very top is there nothing left to scroll.
 */
export function holdStill(area: HTMLElement | null): (() => void) | undefined {
  if (!area) return;
  let top: number | null = null;
  let last: { page: Element; at: number } | null = null;
  const note = () => {
    const page = area.querySelector('[data-inset]');
    // A tab in the background has no size, and reports 0 for everything.
    if (page?.clientHeight) last = { page, at: page.scrollTop };
  };
  const sized = new ResizeObserver(() => {
    if (!area.clientHeight) return;
    const moved = top === null ? 0 : area.offsetTop - top;
    top = area.offsetTop;
    // From where it was: a page scrolled to its end has by now been cut short by the browser.
    if (moved && last?.page.isConnected) last.page.scrollTop = last.at + moved;
    note();
  });
  area.addEventListener('scroll', note, { capture: true, passive: true });
  sized.observe(area);
  return () => {
    area.removeEventListener('scroll', note, { capture: true });
    sized.disconnect();
  };
}
