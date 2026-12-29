/**
 * The single place deciding the three column widths: the middle one is always usable, the side ones give way
 * gradually.
 */
import type { Side } from './areas';
import { LIMITS } from './sizes';

/** The minimum width of the editor. */
export const ROOM = 440;
/** An overlaying right panel still leaves this much, to have somewhere to click outside and close. */
const EDGE = 48;

export interface Fit {
  /** Not enough room to stand beside, so it overlays the editor. */
  floating: Record<Side, boolean>;
  /** The drawn width, possibly smaller than the user's chosen size. */
  drawn: Record<Side, number>;
}

/**
 * `width` is the whole row, `want` the user's chosen size, `room` what the editor needs. Short of room the
 * right panel shrinks first, then the sidebar; still short, the right panel overlays, and finally the
 * sidebar.
 */
export function fitWidths(
  width: number,
  want: Record<Side, number>,
  isOpen: Record<Side, boolean>,
  room = ROOM,
): Fit {
  const { sidebar, 'side-panel': panel } = LIMITS;
  const floating = {
    sidebar: width < room + sidebar.min,
    sidePanel: width < room + panel.min + (isOpen.sidebar ? sidebar.min : 0),
  };
  const docked = (side: Side) => isOpen[side] && !floating[side];
  const drawn = {
    sidebar: want.sidebar,
    sidePanel: floating.sidePanel ? Math.min(want.sidePanel, width - EDGE) : want.sidePanel,
  };
  let over =
    (docked('sidebar') ? drawn.sidebar : 0) +
    (docked('sidePanel') ? drawn.sidePanel : 0) +
    room -
    width;
  for (const [side, { min }] of [
    ['sidePanel', panel],
    ['sidebar', sidebar],
  ] as const) {
    if (over <= 0 || !docked(side)) continue;
    const cut = Math.min(over, drawn[side] - min);
    drawn[side] -= cut;
    over -= cut;
  }
  if (floating.sidebar) drawn.sidebar = Math.min(want.sidebar, width - EDGE);
  return { floating, drawn };
}
