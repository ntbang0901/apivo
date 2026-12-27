import { create } from 'zustand';
import { recall, remember, useMemory } from '@/state/memory';
import { type TabData, useTabs } from '@/state/tabs';
import { isFocusing, leaveFocusMode } from './layout';
import { isSection, openSection } from './openSections';
import { contributions } from './registry';
import { SIZES } from './sizes';
import type { Fit } from './widths';

export type Area = 'sidebar' | 'drawer' | 'sidePanel';
export type Side = Exclude<Area, 'drawer'>;

const FIRST: Record<Area, string | null> = {
  sidebar: 'collections',
  drawer: null,
  sidePanel: null,
};

/** Bấm mở khung phải lần đầu thì thấy mục này, vì nó dùng được ngay khi request chưa có gì. */
const USUAL_PANEL = 'variables';

/**
 * Cửa sổ hẹp thì khung hai bên thu lại, lúc mở ra thì nằm đè lên phần soạn thảo. Chuyện đó chỉ của
 * lúc này, không ghi đè lên bố cục người dùng đã sắp.
 */
export const useFolding = create<
  Fit & {
    /** Khung đang đè lên. */
    peek: Side | null;
  }
>(() => ({
  floating: { sidebar: false, sidePanel: false },
  drawn: { sidebar: SIZES.sidebar, sidePanel: SIZES['side-panel'] },
  peek: null,
}));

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
  const usual = area === 'sidePanel' ? USUAL_PANEL : undefined;
  const next =
    known.find(({ id }) => id === last) ?? known.find(({ id }) => id === usual) ?? known[0];
  // Mở lại thanh bên thì mục nào đang gập vẫn gập.
  if (next) setArea(area, next.id);
}

export function applyFit(fit: Fit): void {
  useFolding.setState(({ peek }) => ({ ...fit, peek: peek && fit.floating[peek] ? peek : null }));
}
