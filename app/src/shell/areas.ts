import type { LayoutStorage } from 'react-resizable-panels';
import { recall, remember, useMemory } from '@/state/memory';
import { useTabs } from '@/state/tabs';
import { contributions } from './registry';

/** Khung nào đang mở. `null` là đang đóng. */
export const useSidebar = () => useMemory<string | null>('sidebar', 'collections');
export const useDrawer = () => useMemory<string | null>('drawer', null);
export const useSidePanel = () => useMemory<string | null>('sidePanel', null);

type Area = 'sidebar' | 'drawer' | 'sidePanel';

export function showArea(area: Area, id: string | null): void {
  const current = recall<string | null>(area, area === 'sidebar' ? 'collections' : null);
  if (current) remember(`last ${area}`, current);
  remember(area, id);
}

/** Đóng khung đang mở, hoặc mở lại đúng mục vừa đóng. */
export function toggleArea(area: Area): void {
  const open = recall<string | null>(area, area === 'sidebar' ? 'collections' : null);
  if (open) {
    showArea(area, null);
    return;
  }
  const active = useTabs.getState().active;
  const known = {
    sidebar: () => contributions('sidebar'),
    drawer: () => contributions('drawers'),
    sidePanel: () => contributions('sidePanels').filter((panel) => panel.accepts(active)),
  }[area]();
  const last = recall<string | null>(`last ${area}`, null);
  const next = known.find(({ id }) => id === last) ?? known[0];
  if (next) remember(area, next.id);
}

/** Tỉ lệ chia khung là chuyện của máy này, không phải của từng workspace. */
export const layoutStorage: LayoutStorage = {
  getItem: (key) => recall<string | null>(`size ${key}`, null, 'app'),
  setItem: (key, value) => remember(`size ${key}`, value, 'app'),
};
