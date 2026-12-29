/** A mark shape. Changing the logo means changing the content of this file. */
export interface MarkShape {
  viewBox: string;
  /**
   * The content of the `<svg>` tag. `id` names the parts so they do not clash when a page has several marks.
   * `mono` keeps only the stroke, in the surrounding text color. `writing` adds the mask that lets
   * `brand/mark.css` write the stroke out.
   */
  markup: (id: (part: string) => string, look?: MarkLook) => string;
}

export interface MarkLook {
  mono?: boolean;
  writing?: boolean;
}

export const TILE = '#ff6c37';
export const INK = '#fffaf5';
/** Corner radius of the tile on a 32 grid: the same proportion as the app icon (186 of 824). */
export const ROUNDING = (32 * 186) / 824;
/** The stroke sits on the tile where it sits on the app icon: inset 60 and scaled 22 on an 824 tile. */
export const INSET = (32 * 60) / 824;
export const SHRINK = (32 * 22) / 824;

/**
 * For the name-to-mark animation: the side of the orange tile in the last frame, and how much the letters are
 * scaled.
 */
export const STAGE_TILE = 184;
export const LETTER_SCALE = 1.3;

/** The `>` brush stroke on a 32 grid. */
export const STROKE =
  'M2.945 6.764 C6.255 4.109 6.982 1.745 9.345 1.745 C10.364 1.745 11.164 2.436 11.855 3.164 C16.622 8.182 28.982 9.491 28.982 14.691 C28.982 17.491 25.273 19.491 21.455 21.782 C17.636 24.073 14.691 25.782 10.727 28.364 C9.2 29.359 7.745 29.891 6.4 29.891 C4.473 29.891 3.018 28.618 3.018 26.691 C3.018 24.218 5.527 22.327 9.527 20.909 C15.636 18.743 22.909 16.109 22.909 14.582 C22.909 13.055 16.545 10.109 10.836 6.909 C9.491 6.155 8.255 5.709 6.945 5.709 C5.636 5.709 4.327 6.218 2.945 6.764 Z';

/** The same stroke, thicker at the shoulder and elbow, for sizes 16 to 20 px. */
const SMALL_STROKE =
  'M1.673 7.309 C4.909 4.073 6.764 0.691 9.345 0.691 C10.727 0.691 11.455 1.564 12.655 2.691 C17.377 7.127 29.564 9.055 29.564 14.655 C29.564 18.655 24.982 20.545 21.636 22.545 C18.291 24.545 14.764 26.145 10.909 28.618 C9.091 29.785 7.636 30.182 6.182 30.182 C3.964 30.182 2.364 28.836 2.364 26.582 C2.364 23.382 5.309 21.636 9.418 20.218 C16.327 17.834 21.818 16.182 21.818 14.582 C21.818 13.309 15.709 10.8 10.4 7.927 C8.582 6.943 7.382 6.473 6 6.473 C4.364 6.473 3.018 6.909 1.673 7.309 Z';

/** The center line of the stroke, from the sharp tip to the round tail. */
const SPINE =
  'M2.945 6.764 C5.818 5.091 7.6 3.564 9.164 3.745 C11.818 4.054 14.473 7.127 19.673 9.2 C23.018 10.533 25.964 12.473 25.964 14.655 C25.964 18.509 14.836 21.564 7.055 25.782';

const drawing =
  (stroke: string) =>
  (id: (part: string) => string, { mono, writing }: MarkLook = {}) => {
    const mask = writing
      ? `<mask id="${id('mask')}" maskUnits="userSpaceOnUse" x="0" y="0" width="32" height="32" style="mask-type:alpha">` +
        `<path id="${id('net')}" d="${SPINE}" pathLength="1" style="fill:none;stroke:#fff;stroke-width:9;stroke-linecap:round;stroke-linejoin:round;stroke-dasharray:1 2"/>` +
        `</mask>`
      : '';
    const line =
      `<path id="${id('stroke')}" d="${stroke}" style="fill:${mono ? 'currentColor' : INK}"` +
      `${writing ? ` mask="url(#${id('mask')})"` : ''}/>`;
    // Without a tile the stroke uses the whole grid.
    if (mono) return mask + line;
    return (
      `<rect width="32" height="32" rx="${ROUNDING.toFixed(3)}" style="fill:${TILE}"/>` +
      `<g transform="translate(${INSET.toFixed(3)} ${INSET.toFixed(3)}) scale(${SHRINK.toFixed(5)})">${mask}${line}</g>`
    );
  };

/** The `small` cut is for sizes up to 20 px. */
export const MARK: { full: MarkShape; small: MarkShape } = {
  full: { viewBox: '0 0 32 32', markup: drawing(STROKE) },
  small: { viewBox: '0 0 32 32', markup: drawing(SMALL_STROKE) },
};
