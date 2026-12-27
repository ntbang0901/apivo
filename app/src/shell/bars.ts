import { t } from '@/i18n';
import { recall, remember, useMemory } from '@/state/memory';
import { useTabs } from '@/state/tabs';
import type { MenuEntry } from '@/ui/Menu';
import { contributions } from './registry';

export type BarId = 'rail' | 'panels' | 'status';

interface Arrangement {
  hidden: string[];
  /** Thứ tự người dùng đã xếp. Trống là như app sắp sẵn. */
  order: string[];
}

interface BarItem {
  id: string;
  title: string;
  /** Nửa trái hay nửa phải của thanh. */
  side?: 'left' | 'right';
  /** Chưa dùng được với tab đang mở nên không hiện, dù người dùng không giấu nó. */
  absent?: boolean;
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

/**
 * Mục của thanh bên, tab trước rồi tới mục gập. Để liền nhóm thì mục mới của bản sau đứng cạnh đúng
 * hàng xóm cùng nhóm, không bị kéo theo một mục của nhóm kia.
 */
export const sidebarViews = () =>
  contributions('sidebar').toSorted(
    (a, b) => Number(a.place === 'section') - Number(b.place === 'section'),
  );

const change = (bar: BarId, some: Partial<Arrangement>) =>
  remember(keyOf(bar), { ...recall(keyOf(bar), PLAIN, 'app'), ...some }, 'app');

const resetBar = (bar: BarId): void => remember(keyOf(bar), null, 'app');

/** Mọi mục có thể nằm trên thanh, theo thứ tự app sắp sẵn. */
function barItems(bar: BarId): BarItem[] {
  if (bar === 'status') {
    return contributions('status').map(({ id, title, side }) => ({
      id,
      title: title?.() ?? id,
      side,
    }));
  }
  if (bar === 'rail') {
    // Biểu tượng và mục gập là hai nhóm, đổi chỗ chỉ trong nhóm của nó.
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

/** Mục người dùng thấy ở ngay cạnh. Đổi chỗ với một mục đang khuất thì trên màn hình không có gì đổi. */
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

/** Hiện lại mọi mục đang ẩn, thứ tự người dùng xếp vẫn giữ. */
export const showAllItems = (bar: BarId): void => change(bar, { hidden: [] });

const useArrangement = (bar: BarId): Arrangement => useMemory(keyOf(bar), PLAIN, 'app')[0];

/** Những mục đang hiện, theo thứ tự người dùng xếp. */
export function useBar<T extends { id: string }>(bar: BarId, items: T[]): T[] {
  const { hidden, order } = useArrangement(bar);
  return arrange(items, order).filter(({ id }) => !hidden.includes(id));
}

/** Menu của một thanh. Bấm chuột phải vào mục nào, mang `data-bar-item`, thì xếp được mục đó. */
export function barMenu(bar: BarId, target?: Element): MenuEntry[] {
  const { hidden, order } = recall(keyOf(bar), PLAIN, 'app');
  const items = arrange(barItems(bar), order);
  const clicked = target?.closest('[data-bar-item]')?.getAttribute('data-bar-item');
  return [
    { heading: t('Hiện trên thanh này') },
    ...items.map(({ id, title }) => ({
      label: title,
      checked: !hidden.includes(id),
      onSelect: () => toggleItem(bar, id),
    })),
    ...(clicked
      ? [
          '-' as const,
          {
            label: t('Đưa lên trước'),
            disabled: !neighbour(items, hidden, clicked, -1),
            onSelect: () => moveItem(bar, clicked, -1),
          },
          {
            label: t('Đưa ra sau'),
            disabled: !neighbour(items, hidden, clicked, 1),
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
