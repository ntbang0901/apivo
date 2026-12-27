import { create } from 'zustand';
import { recall, remember, useMemory } from '@/state/memory';
import { type TabData, useTabs } from '@/state/tabs';
import { isFocusing, leaveFocusMode } from './layout';
import { isSection, openSection } from './openSections';
import { contributions } from './registry';

export type Area = 'sidebar' | 'drawer' | 'sidePanel';
export type Side = Exclude<Area, 'drawer'>;

const FIRST: Record<Area, string | null> = {
  sidebar: 'collections',
  drawer: null,
  sidePanel: null,
};

/**
 * Cửa sổ hẹp thì khung hai bên thu lại, lúc mở ra thì nằm đè lên phần soạn thảo. Chuyện đó chỉ của
 * lúc này, không ghi đè lên bố cục người dùng đã sắp.
 */
export const useFolding = create<{
  floating: Record<Side, boolean>;
  /** Khung đang đè lên. */
  peek: Side | null;
}>(() => ({ floating: { sidebar: false, sidePanel: false }, peek: null }));

const isFloating = (area: Area) => area !== 'drawer' && useFolding.getState().floating[area];

/** Chuỗi trống là người dùng đã đóng. `null` trong bộ nhớ nghĩa là chưa từng chọn. */
const wanted = (area: Area): string | null => recall<string | null>(area, FIRST[area]) || null;

/** Khung phải nói về tab đang mở, nên có mục chỉ dùng được với vài loại tab. */
const panelsFor = (tab: TabData | null) =>
  contributions('sidePanels').filter((panel) => panel.accepts(tab));
const fits = (id: string | null, tab: TabData | null) =>
  panelsFor(tab).some((panel) => panel.id === id);

/** Mục đang hiện trong khung, `null` là không thấy khung. */
function shownIn(area: Area): string | null {
  const id = wanted(area);
  const isHidden =
    isFocusing() ||
    (isFloating(area) && useFolding.getState().peek !== area) ||
    (area === 'sidePanel' && !fits(id, useTabs.getState().active));
  return isHidden ? null : id;
}

function useArea(area: Area): [string | null, (id: string | null) => void] {
  const [id] = useMemory<string | null>(area, FIRST[area]);
  const isHidden = useFolding(
    ({ floating, peek }) => area !== 'drawer' && floating[area] && peek !== area,
  );
  return [isHidden ? null : id || null, (next) => showArea(area, next)];
}

/** Khung nào đang mở. `null` là đang đóng. */
export const useSidebar = () => useArea('sidebar');
export const useDrawer = () => useArea('drawer');
export function useSidePanel(): ReturnType<typeof useArea> {
  const [id, show] = useArea('sidePanel');
  const active = useTabs((state) => state.active);
  return [fits(id, active) ? id : null, show];
}

export function showArea(area: Area, id: string | null): void {
  // Đi tới một mục gập là muốn thấy bên trong nó.
  if (area === 'sidebar' && id !== null && isSection(id)) openSection(id);
  setArea(area, id);
}

/** Như `showArea`, nhưng không đụng tới mục nào đang gập trong thanh bên. */
export function setArea(area: Area, id: string | null): void {
  // Đang tập trung thì không khung nào hiện ra được.
  if (id !== null) leaveFocusMode();
  if (area !== 'drawer' && isFloating(area)) {
    useFolding.setState({ peek: id === null ? null : area });
    // Cất khung đang đè lên không có nghĩa là lần sau, lúc cửa sổ rộng, cũng không muốn thấy nó.
    if (id === null) return;
  }
  const current = wanted(area);
  if (current) remember(`last ${area}`, current);
  remember(area, id ?? '');
}

/** Mở đúng mục này, hoặc đóng khung khi mục này đang hiện. */
export const toggleView = (area: Area, id: string): void =>
  showArea(area, shownIn(area) === id ? null : id);

/** Có mục nào của khung phải dùng được với tab đang mở. */
export const hasSidePanel = (): boolean => panelsFor(useTabs.getState().active).length > 0;

/** Đóng khung đang mở, hoặc mở lại đúng mục vừa đóng. */
export function toggleArea(area: Area): void {
  if (shownIn(area)) {
    showArea(area, null);
    return;
  }
  const known = {
    sidebar: () => contributions('sidebar'),
    drawer: () => contributions('drawers'),
    sidePanel: () => panelsFor(useTabs.getState().active),
  }[area]();
  const last = wanted(area) ?? recall<string | null>(`last ${area}`, null);
  const next = known.find(({ id }) => id === last) ?? known[0];
  // Mở lại thanh bên thì mục nào đang gập vẫn gập.
  if (next) setArea(area, next.id);
}

/** Bề ngang ít nhất của phần soạn thảo, hẹp hơn thì khung bên cạnh phải nhường chỗ. */
export const ROOM = 440;

/** Khung nào phải nằm đè lên khi vùng giữa hai thanh biểu tượng rộng `width` pixel. */
export function chooseFloating(
  width: number,
  sizes: Record<Side, number>,
  isSidebarOpen: boolean,
): Record<Side, boolean> {
  const sidebar = width - sizes.sidebar < ROOM;
  const taken = isSidebarOpen && !sidebar ? sizes.sidebar : 0;
  return { sidebar, sidePanel: width - taken - sizes.sidePanel < ROOM };
}

export function applyFloating(floating: Record<Side, boolean>): void {
  useFolding.setState(({ peek }) => ({ floating, peek: peek && floating[peek] ? peek : null }));
}
