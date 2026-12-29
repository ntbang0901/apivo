/**
 * Choices that live only inside one tab's panes: filter text, zoom, scroll position. A hidden tab can be
 * removed from the page, so they are kept here and coming back looks the same. Closing the tab drops them.
 */
import { createContext, type RefCallback, use, useCallback, useRef, useState } from 'react';
import { currentWorkspace } from '@/engine/client';
import { allTabs, type TabData, tabKey, useTabs } from './tabStore';

const held = new Map<string, Map<string, { of: string; value: unknown }>>();

const nameOf = (tab: TabData): string => `${currentWorkspace()} ${tabKey(tab)}`;

useTabs.subscribe(({ model }, before) => {
  if (model === before.model || !held.size) return;
  const open = new Set(allTabs(model).map(nameOf));
  for (const tab of held.keys()) if (!open.has(tab)) held.delete(tab);
});

/** The tab holding the part being drawn. `null` outside any tab, where nothing is remembered. */
export const HeldIn = createContext<TabData | null>(null);

function useSlot(name: string, of: string) {
  const tab = use(HeldIn);
  const place = tab && nameOf(tab);
  const read = () => {
    const last = place ? held.get(place)?.get(name) : undefined;
    return last?.of === of ? last : undefined;
  };
  const write = (value: unknown) => {
    if (!place) return;
    const mine = held.get(place) ?? new Map();
    held.set(place, mine.set(name, { of, value }));
  };
  const latest = useRef({ read, write });
  latest.current = { read, write };
  return latest;
}

/**
 * Like `useState`, but it survives the tab being removed and rebuilt. `of` is what the value is about; when
 * it changes the value starts again from `initial`.
 */
export function useHeld<T>(
  name: string,
  initial: T,
  of = '',
): [T, (next: T | ((old: T) => T)) => void] {
  const slot = useSlot(name, of);
  const [value, setValue] = useState<T>(() => {
    const last = slot.current.read();
    return last ? (last.value as T) : initial;
  });
  const now = useRef(value);
  const change = useCallback(
    (next: T | ((old: T) => T)) => {
      now.current = typeof next === 'function' ? (next as (old: T) => T)(now.current) : next;
      setValue(now.current);
      slot.current.write(now.current);
    },
    [slot],
  );
  return [value, change];
}

/**
 * Content that arrives late leaves the pane too short to scroll to the old place, so this many milliseconds
 * are allowed for it.
 */
const PATIENCE = 2000;

/** Attach to a scroll pane to bring it back to where it was. */
export function useHeldScroll(name: string): RefCallback<HTMLElement> {
  const slot = useSlot(`scroll ${name}`, '');
  return useCallback(
    (box: HTMLElement | null) => {
      if (!box) return;
      const last = slot.current.read();
      const back = last ? goBack(box, last.value as Spot) : null;
      const note = () => {
        // WebKit reports 0 for a hidden pane, and a pane that is still too short cannot go back to its old
        // place yet.
        if (!box.clientHeight || back?.isWaiting()) return;
        slot.current.write({ top: box.scrollTop, left: box.scrollLeft });
      };
      box.addEventListener('scroll', note, { passive: true });
      return () => {
        back?.stop();
        box.removeEventListener('scroll', note);
      };
    },
    [slot],
  );
}

interface Spot {
  top: number;
  left: number;
}

/**
 * Brings a pane back to where it was, now or as soon as its content is long enough. Listens to every change
 * of the pane, because both kinds of news arrive before painting: nobody sees the wrong state.
 */
export function goBack(box: HTMLElement, { top, left }: Spot) {
  let placed = box.scrollTop;
  let isDone = false;
  const isMoved = () => Math.abs(box.scrollTop - placed) > 1;
  const place = () => {
    // Once the user has scrolled, do not pull them back.
    if (isMoved()) return stop();
    box.scrollTop = top;
    box.scrollLeft = left;
    placed = box.scrollTop;
    if (Math.abs(placed - top) <= 1) stop();
  };
  const filled = new MutationObserver(place);
  const shown = new ResizeObserver(place);
  const stop = () => {
    isDone = true;
    clearTimeout(timer);
    filled.disconnect();
    shown.disconnect();
  };
  const timer = setTimeout(stop, PATIENCE);
  filled.observe(box, { childList: true, subtree: true, attributeFilter: ['style'] });
  shown.observe(box);
  place();
  return { stop, isWaiting: () => !isDone && !isMoved() };
}
