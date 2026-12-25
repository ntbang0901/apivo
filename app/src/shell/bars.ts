import { t } from '@/i18n';
import { recall, remember, useMemory } from '@/state/memory';
import type { MenuEntry } from '@/ui/Menu';
import { contributions } from './registry';

export type BarId = 'rail' | 'panels' | 'status';

interface Arrangement {
  hidden: string[];
  /** Thứ tự người dùng đã xếp. Trống là như app sắp sẵn. */
  order: string[];
}

export interface BarItem {
  id: string;
  title: string;
}

const PLAIN: Arrangement = { hidden: [], order: [] };
const keyOf = (bar: BarId) => `bar ${bar}`;

/** Xếp theo ý người dùng. Mục mới có ở bản app sau thì đứng cạnh hàng xóm mà app định cho nó. */
export function arrange<T extends { id: string }>(items: T[], order: string[]): T[] {
  const done = order.flatMap((id) => items.find((item) => item.id === id) ?? []);
  items.forEach((item, index) => {
    if (done.includes(item)) return;
    const before = items.slice(0, index).findLast((other) => done.includes(other));
    done.splice(before ? done.indexOf(before) + 1 : 0, 0, item);
  });
  return done;
}

const change = (bar: BarId, some: Partial<Arrangement>) =>
  remember(keyOf(bar), { ...recall(keyOf(bar), PLAIN, 'app'), ...some }, 'app');

export const resetBar = (bar: BarId): void => remember(keyOf(bar), null, 'app');

/** Mọi mục có thể nằm trên thanh, theo thứ tự app sắp sẵn. */
export function barItems(bar: BarId): BarItem[] {
  if (bar === 'status') {
    return contributions('status').map(({ id, title }) => ({ id, title: title?.() ?? id }));
  }
  const all = contributions(bar === 'rail' ? 'sidebar' : 'sidePanels');
  return all.map(({ id, title }) => ({ id, title: title() }));
}

export function toggleItem(bar: BarId, id: string): void {
  const { hidden } = recall(keyOf(bar), PLAIN, 'app');
  change(bar, {
    hidden: hidden.includes(id) ? hidden.filter((other) => other !== id) : [...hidden, id],
  });
}

export function moveItem(bar: BarId, id: string, step: 1 | -1): void {
  const { order } = recall(keyOf(bar), PLAIN, 'app');
  const ids = arrange(barItems(bar), order).map((item) => item.id);
  const from = ids.indexOf(id);
  const to = from + step;
  if (from < 0 || to < 0 || to >= ids.length) return;
  change(bar, { order: ids.toSpliced(from, 1).toSpliced(to, 0, id) });
}

export const useArrangement = (bar: BarId): Arrangement => useMemory(keyOf(bar), PLAIN, 'app')[0];

/** Những mục đang hiện, theo thứ tự người dùng xếp. */
export function useBar<T extends { id: string }>(bar: BarId, items: T[]): T[] {
  const { hidden, order } = useArrangement(bar);
  return arrange(items, order).filter(({ id }) => !hidden.includes(id));
}

/** Menu khi bấm chuột phải vào thanh. Mục bị bấm mang `data-bar-item`. */
export function barMenu(bar: BarId, target: Element): MenuEntry[] {
  const { hidden, order } = recall(keyOf(bar), PLAIN, 'app');
  const items = arrange(barItems(bar), order);
  const clicked = target.closest('[data-bar-item]')?.getAttribute('data-bar-item');
  const at = items.findIndex(({ id }) => id === clicked);
  return [
    { heading: t('Hiện trên thanh này') },
    ...items.map(({ id, title }) => ({
      label: title,
      checked: !hidden.includes(id),
      onSelect: () => toggleItem(bar, id),
    })),
    ...(clicked && at >= 0
      ? [
          '-' as const,
          {
            label: t('Đưa lên trước'),
            disabled: at === 0,
            onSelect: () => moveItem(bar, clicked, -1),
          },
          {
            label: t('Đưa ra sau'),
            disabled: at === items.length - 1,
            onSelect: () => moveItem(bar, clicked, 1),
          },
        ]
      : []),
    '-',
    {
      label: t('Về như lúc đầu'),
      disabled: hidden.length === 0 && order.length === 0,
      onSelect: () => resetBar(bar),
    },
  ];
}
