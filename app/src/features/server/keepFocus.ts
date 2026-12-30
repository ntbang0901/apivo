/**
 * A row that is gone, or a notice that was answered, takes the keyboard with it and leaves it on nothing.
 * Moves it to the row that took its place, or else to the heading of the page.
 */
export function keepFocus(area: HTMLElement | null): (() => void) | undefined {
  if (!area) return;
  let last: Element | null = null;
  let row = -1;
  const rows = () => [...area.querySelectorAll('table:not([data-many]) tbody > tr')];
  const note = ({ target }: FocusEvent) => {
    last = target as Element;
    const own = last.closest('tr');
    row = own ? rows().indexOf(own) : -1;
  };
  const changed = new MutationObserver(() => {
    if (!last || last.isConnected) return;
    last = null;
    if (document.activeElement && document.activeElement !== document.body) return;
    const left = rows();
    const next = row < 0 ? undefined : left[Math.min(row, left.length - 1)];
    const target = [...(next?.querySelectorAll('button') ?? [])].at(-1) ?? area.querySelector('h2');
    target?.focus({ preventScroll: true });
  });
  area.addEventListener('focusin', note);
  changed.observe(area, { childList: true, subtree: true });
  return () => {
    area.removeEventListener('focusin', note);
    changed.disconnect();
  };
}
