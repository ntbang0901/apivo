import { t } from '@/i18n';
import { recall, remember, useMemory } from '@/state/memory';
import { useTabs } from '@/state/tabs';
import type { MenuEntry } from '@/ui/Menu';
import { contributions } from './registry';

export type BarId = 'rail' | 'panels' | 'status';

interface Arrangement {
  hidden: string[];
  /** The order the user arranged. Empty means the app's default. */
  order: string[];
}

interface BarItem {
  id: string;
  title: string;
  /** The left or right half of the bar. */
  side?: 'left' | 'right';
  /** Not usable with the open tab, so hidden although the user did not hide it. */
  absent?: boolean;
}

const PLAIN: Arrangement = { hidden: [], order: [] };
const keyOf = (bar: BarId) => `bar ${bar}`;

/** The user's order. New entries of a later version stand beside the neighbour the app intends for them. */
export function arrange<T extends { id: string }>(items: T[], order: string[]): T[] {
  const done = order.flatMap((id) => items.find((item) => item.id === id) ?? []);
  items.forEach((item, index) => {
    if (done.includes(item)) return;
    const before = items.slice(0, index).findLast((other) => done.includes(other));
    done.splice(before ? done.indexOf(before) + 1 : 0, 0, item);
  });
  return done;
}

/**
 * Sidebar entries, tabs first then collapsible sections. Kept grouped so a later version's new entry stands
 * next to its own group's neighbour, not dragged along by one of the other group.
 */
export const sidebarViews = () =>
  contributions('sidebar').toSorted(
    (a, b) => Number(a.place === 'section') - Number(b.place === 'section'),
  );

const change = (bar: BarId, some: Partial<Arrangement>) =>
  remember(keyOf(bar), { ...recall(keyOf(bar), PLAIN, 'app'), ...some }, 'app');

const resetBar = (bar: BarId): void => remember(keyOf(bar), null, 'app');

/** Every entry that can be on a bar, in the app's default order. */
function barItems(bar: BarId): BarItem[] {
  if (bar === 'status') {
    return contributions('status').map(({ id, title, side }) => ({
      id,
      title: title?.() ?? id,
      side,
    }));
  }
  if (bar === 'rail') {
    // Icons and collapsible sections are two groups; reordering stays within a group.
    return sidebarViews().map(({ id, title, place }) => ({
      id,
      title: title(),
      side: place === 'tab' ? ('left' as const) : ('right' as const),
    }));
  }
  const { active } = useTabs.getState();
  return contributions('sidePanels').map(({ id, title, accepts }) => ({
    id,
    title: title(),
    absent: !accepts(active),
  }));
}

function toggleItem(bar: BarId, id: string): void {
  const { hidden } = recall(keyOf(bar), PLAIN, 'app');
  change(bar, {
    hidden: hidden.includes(id) ? hidden.filter((other) => other !== id) : [...hidden, id],
  });
}

/** The entry the user sees right beside. Swapping with a hidden one changes nothing on screen. */
function neighbour(items: BarItem[], hidden: string[], id: string, step: 1 | -1) {
  const from = items.findIndex((item) => item.id === id);
  const beside = step > 0 ? items.slice(from + 1) : items.slice(0, from).toReversed();
  return beside.find(
    (item) => item.side === items[from]?.side && !item.absent && !hidden.includes(item.id),
  );
}

function moveItem(bar: BarId, id: string, step: 1 | -1): void {
  const { hidden, order } = recall(keyOf(bar), PLAIN, 'app');
  const items = arrange(barItems(bar), order);
  const other = neighbour(items, hidden, id, step);
  if (!other) return;
  const ids = items.map((item) => item.id).filter((one) => one !== id);
  change(bar, { order: ids.toSpliced(ids.indexOf(other.id) + (step > 0 ? 1 : 0), 0, id) });
}

/** Shows every hidden entry again, keeping the user's order. */
export const showAllItems = (bar: BarId): void => change(bar, { hidden: [] });

const useArrangement = (bar: BarId): Arrangement => useMemory(keyOf(bar), PLAIN, 'app')[0];

/** The entries shown, in the user's order. */
export function useBar<T extends { id: string }>(bar: BarId, items: T[]): T[] {
  const { hidden, order } = useArrangement(bar);
  return arrange(items, order).filter(({ id }) => !hidden.includes(id));
}

/** A bar's menu. Right-clicking an entry carrying `data-bar-item` arranges that entry. */
export function barMenu(bar: BarId, target?: Element): MenuEntry[] {
  const { hidden, order } = recall(keyOf(bar), PLAIN, 'app');
  const items = arrange(barItems(bar), order);
  const clicked = target?.closest('[data-bar-item]')?.getAttribute('data-bar-item');
  return [
    { heading: t('Show on this bar') },
    ...items.map(({ id, title }) => ({
      label: title,
      checked: !hidden.includes(id),
      onSelect: () => toggleItem(bar, id),
    })),
    ...(clicked
      ? [
          '-' as const,
          {
            label: t('Move earlier'),
            disabled: !neighbour(items, hidden, clicked, -1),
            onSelect: () => moveItem(bar, clicked, -1),
          },
          {
            label: t('Move later'),
            disabled: !neighbour(items, hidden, clicked, 1),
            onSelect: () => moveItem(bar, clicked, 1),
          },
        ]
      : []),
    '-',
    {
      label: t('Back to default'),
      disabled: hidden.length === 0 && order.length === 0,
      onSelect: () => resetBar(bar),
    },
  ];
}
