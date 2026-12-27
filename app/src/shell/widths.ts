/** Nơi duy nhất quyết định bề rộng ba cột: cột giữa luôn đủ dùng, khung hai bên nhường dần. */
import type { Side } from './areas';
import { LIMITS } from './sizes';

/** Bề ngang ít nhất của phần soạn thảo. */
export const ROOM = 440;
/** Khung phải đè lên thì vẫn chừa lại chừng này, để còn chỗ bấm ra ngoài mà đóng. */
const EDGE = 48;

export interface Fit {
  /** Không đủ chỗ đứng cạnh nên nằm đè lên phần soạn thảo. */
  floating: Record<Side, boolean>;
  /** Bề rộng vẽ ra, có thể nhỏ hơn cỡ người dùng đã chọn. */
  drawn: Record<Side, number>;
}

/**
 * `width` là bề ngang cả hàng, `want` là cỡ người dùng đã chọn, `room` là chỗ phần soạn cần. Thiếu chỗ
 * thì khung phải co trước, rồi tới thanh bên; vẫn thiếu thì khung phải nổi đè lên, sau cùng mới tới
 * thanh bên.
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
