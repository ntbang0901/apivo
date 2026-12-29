import { type RefObject, useEffect } from 'react';
import type { KeyboardMoveAnnouncementArgs } from 'react-resizable-panels';
import { t } from '@/i18n';
import { followFocus, type TabData, useTabs } from '@/state/tabs';
import { undoLast } from '@/state/undo';
import { tabName } from './tabNames';

/**
 * The library only knows the user touched the tab row. Tab content is drawn through a portal so this has to
 * be reported, or Send and Save act on the request in the other group.
 */
function touchPane({ target }: Event): void {
  const pane = (target as Element).closest('[data-tab-panels]')?.closest('[data-tabset]');
  if (pane && !pane.hasAttribute('data-tabset-active')) {
    pane.querySelector('[data-tabset-header]')?.dispatchEvent(new FocusEvent('focusin'));
  }
  setTimeout(followFocus);
}

function showSelected(area: Element | null): void {
  for (const tab of area?.querySelectorAll('[data-tab-selected]') ?? []) {
    tab.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  }
}

/** A tab narrower than this with a cut name fades instead of using an ellipsis (see the tab CSS). */
const NARROW = 110;

const isCut = (element: Element) => element.scrollWidth > element.clientWidth + 1;

/**
 * Only changes how text is cut, not padding: changing padding changes width, then measures again, never
 * stopping.
 */
function markNarrow(tabs: ResizeObserverEntry[]): void {
  for (const { target } of tabs) {
    const tab = target as HTMLElement;
    const clipped = tab.offsetWidth < NARROW && [...tab.querySelectorAll('span')].some(isCut);
    tab.toggleAttribute('data-narrow', clipped);
  }
}

/** What the tab row needs that the library does not do itself. */
export function TabStripCare({ area }: { area: RefObject<HTMLDivElement | null> }) {
  const model = useTabs((state) => state.model);
  // biome-ignore lint/correctness/useExhaustiveDependencies: the tab row changes whenever `model` does
  useEffect(() => {
    // A narrowing tab row can push the current tab out of view.
    const observer = new ResizeObserver(() => showSelected(area.current));
    const lists = area.current?.querySelectorAll('[data-tab-list]') ?? [];
    lists.forEach((list, index) => {
      const name = t('Tabs, pane {number}', { number: index + 1 });
      list.setAttribute('aria-label', lists.length > 1 ? name : t('Tabs'));
      observer.observe(list);
    });
    showSelected(area.current);
    const widths = new ResizeObserver(markNarrow);
    for (const tab of area.current?.querySelectorAll('[data-tab]') ?? []) widths.observe(tab);
    return () => {
      observer.disconnect();
      widths.disconnect();
    };
  }, [area, model]);
  useEffect(() => {
    // In a text field this key belongs to the field, so only take it on the tab row or nowhere.
    const undo = (event: KeyboardEvent) => {
      const { key, metaKey, ctrlKey, shiftKey, altKey, target } = event;
      if (key.toLowerCase() !== 'z' || !(metaKey || ctrlKey) || shiftKey || altKey) return;
      const onTabs = (target as Element).closest('[data-tabset-header]') !== null;
      if ((!onTabs && target !== document.body) || event.defaultPrevented) return;
      event.preventDefault();
      void undoLast();
    };
    window.addEventListener('keydown', undo);
    return () => window.removeEventListener('keydown', undo);
  }, []);
  useEffect(() => {
    const box = area.current;
    if (!box) return;
    // Mice usually only have a vertical wheel, while the tab row is horizontal.
    const scroll = (event: WheelEvent) => {
      const list = (event.target as Element).closest('[data-tab-list]');
      if (!list || event.deltaX || event.shiftKey || list.scrollWidth <= list.clientWidth) return;
      list.scrollLeft += event.deltaY;
      event.preventDefault();
    };
    box.addEventListener('wheel', scroll, { passive: false });
    box.addEventListener('focusin', touchPane);
    box.addEventListener('pointerdown', touchPane);
    return () => {
      box.removeEventListener('wheel', scroll);
      box.removeEventListener('focusin', touchPane);
      box.removeEventListener('pointerdown', touchPane);
    };
  }, [area]);
  return null;
}

/** The announcement for screen readers when switching tabs by keyboard. */
export function describeMove(move: KeyboardMoveAnnouncementArgs<TabData>): string {
  const { type, tab, targetIndex, targetCount } = move;
  const name = tabName(tab.data);
  if (type === 'drop') return t('Moved tab {name}', { name });
  if (type === 'cancel') return t('Tab {name} stays where it was', { name });
  if (type === 'start') {
    return t('Moving tab {name}. Arrow keys choose a place, Enter drops it, Escape cancels.', {
      name,
    });
  }
  return t('Place {number} of {count}', { number: targetIndex + 1, count: targetCount });
}
