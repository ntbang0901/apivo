import { create } from 'zustand';
import { keepApart } from './apart';
import { isAlive } from './closedTabs';
import { EXAMPLE } from './examples';
import { useSettings } from './settings';
import {
  goToTab,
  openExample,
  openItem,
  openTab,
  type TabData,
  tabKey,
  tabsetOf,
  useTabs,
} from './tabs';

const KEPT = 50;

interface Visits {
  /** Những tab đã xem, theo đúng thứ tự xem. */
  list: TabData[];
  /** Đang đứng ở mục nào. */
  at: number;
}
const NONE: Visits = { list: [], at: -1 };
const useVisits = create<Visits>(() => NONE);

/** Lui rồi xem tab khác thì đoạn phía trước bỏ đi, như trong trình duyệt. */
useTabs.subscribe(({ active }, before) => {
  const { list, at } = useVisits.getState();
  const here = list[at];
  if (!active || active === before.active || (here && tabKey(here) === tabKey(active))) return;
  const { type, id } = active;
  const next = [...list.slice(0, at + 1), { type, id }].slice(-KEPT);
  useVisits.setState({ list: next, at: next.length - 1 });
});

keepApart(useVisits.getState, (visits) => useVisits.setState(visits));

/** Tab gần nhất ở phía đó còn mở được. Tab đã đóng vẫn tính, vì lui về là mở lại nó. */
function nextAt(step: 1 | -1): number | null {
  const { list, at } = useVisits.getState();
  for (let index = at + step; index >= 0; index += step) {
    const tab = list[index];
    if (!tab) return null;
    if (isAlive(tab)) return index;
  }
  return null;
}

export function useCanStep(step: 1 | -1): boolean {
  useTabs(({ model }) => model);
  useVisits();
  return nextAt(step) !== null;
}

export const canStep = (step: 1 | -1): boolean => nextAt(step) !== null;

/** Về tab đã xem ngay trước, hoặc trở lại tab vừa rời đi. */
export function stepVisit(step: 1 | -1): void {
  const at = nextAt(step);
  const tab = at === null ? undefined : useVisits.getState().list[at];
  if (at === null || !tab) return;
  useVisits.setState({ at });
  const options = { preview: useSettings.getState().previewTabs };
  if (tabsetOf(tab)) goToTab(tabKey(tab));
  else if (tab.type === 'item') openItem(tab.id, options);
  else if (tab.type === EXAMPLE) openExample(tab.id, options);
  else openTab(tab);
}
