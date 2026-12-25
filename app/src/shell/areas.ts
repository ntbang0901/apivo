import type { LayoutStorage } from 'react-resizable-panels';
import { create } from 'zustand';
import { recall, remember, useMemory } from '@/state/memory';
import { useTabs } from '@/state/tabs';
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

/** Mục đang hiện trong khung, `null` là không thấy khung. */
function shownIn(area: Area): string | null {
  return isFloating(area) && useFolding.getState().peek !== area ? null : wanted(area);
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
export const useSidePanel = () => useArea('sidePanel');

export function showArea(area: Area, id: string | null): void {
  if (area !== 'drawer' && isFloating(area)) {
    useFolding.setState({ peek: id === null ? null : area });
    // Cất khung đang đè lên không có nghĩa là lần sau, lúc cửa sổ rộng, cũng không muốn thấy nó.
    if (id === null) return;
  }
  const current = wanted(area);
  if (current) remember(`last ${area}`, current);
  remember(area, id ?? '');
}

/** Đóng khung đang mở, hoặc mở lại đúng mục vừa đóng. */
export function toggleArea(area: Area): void {
  if (shownIn(area)) {
    showArea(area, null);
    return;
  }
  const active = useTabs.getState().active;
  const known = {
    sidebar: () => contributions('sidebar'),
    drawer: () => contributions('drawers'),
    sidePanel: () => contributions('sidePanels').filter((panel) => panel.accepts(active)),
  }[area]();
  const last = wanted(area) ?? recall<string | null>(`last ${area}`, null);
  const next = known.find(({ id }) => id === last) ?? known[0];
  if (next) showArea(area, next.id);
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

/** Tỉ lệ chia khung là chuyện của máy này, không phải của từng workspace. */
export const layoutStorage: LayoutStorage = {
  getItem: (key) => recall<string | null>(`size ${key}`, null, 'app'),
  setItem: (key, value) => remember(`size ${key}`, value, 'app'),
};
