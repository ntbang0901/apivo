import { create } from 'zustand';
import { recall, remember, useMemory } from '@/state/memory';
import { useSettings } from '@/state/settings';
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

/** The section seen on first opening the right panel, since it is useful even while the request is empty. */
const USUAL_PANEL = 'variables';

/**
 * A narrow window folds both side panels, and opening them overlays the editor. That is only for now and does
 * not overwrite the layout the user arranged.
 */
export const useFolding = create<
  Fit & {
    /** The panel overlaying. */
    peek: Side | null;
  }
>(() => ({
  floating: { sidebar: false, sidePanel: false },
  drawn: { sidebar: SIZES.sidebar, sidePanel: SIZES['side-panel'] },
  peek: null,
}));

const isFloating = (area: Area) => area !== 'drawer' && useFolding.getState().floating[area];

/** An empty string means the user closed it. `null` in memory means never chosen. */
const wanted = (area: Area): string | null => recall<string | null>(area, FIRST[area]) || null;

/** The right panel talks about the open tab, so some sections only work with some tab kinds. */
const panelsFor = (tab: TabData | null) =>
  contributions('sidePanels').filter((panel) => panel.accepts(tab));
const fits = (id: string | null, tab: TabData | null) =>
  panelsFor(tab).some((panel) => panel.id === id);

/** The section shown in the panel, `null` when the panel is not visible. */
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

/** Which panel is open. `null` when closed. */
export const useSidebar = () => useArea('sidebar');
export const useDrawer = () => useArea('drawer');
export function useSidePanel(): ReturnType<typeof useArea> {
  const [id, show] = useArea('sidePanel');
  const active = useTabs((state) => state.active);
  // Which sections there are also depends on what is turned on.
  useSettings(({ agents }) => agents?.enabled);
  return [fits(id, active) ? id : null, show];
}

export function showArea(area: Area, id: string | null): void {
  // Going to a collapsed section means wanting to see inside it.
  if (area === 'sidebar' && id !== null && isSection(id)) openSection(id);
  setArea(area, id);
}

/** Like `showArea`, but leaves collapsed sidebar sections alone. */
export function setArea(area: Area, id: string | null): void {
  // In focus mode no panel can show.
  if (id !== null) leaveFocusMode();
  if (area !== 'drawer' && isFloating(area)) {
    useFolding.setState({ peek: id === null ? null : area });
    // Putting away the overlaying panel does not mean not wanting it next time in a wide window.
    if (id === null) return;
  }
  const current = wanted(area);
  if (current) remember(`last ${area}`, current);
  remember(area, id ?? '');
}

/** Opens exactly this section, or closes the panel when it is showing. */
export const toggleView = (area: Area, id: string): void =>
  showArea(area, shownIn(area) === id ? null : id);

/** Whether any right panel section works with the open tab. */
export const hasSidePanel = (): boolean => panelsFor(useTabs.getState().active).length > 0;

/** Closes the open panel, or reopens the section just closed. */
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
  // Reopening the sidebar keeps collapsed sections collapsed.
  if (next) setArea(area, next.id);
}

export function applyFit(fit: Fit): void {
  useFolding.setState(({ peek }) => ({ ...fit, peek: peek && fit.floating[peek] ? peek : null }));
}
