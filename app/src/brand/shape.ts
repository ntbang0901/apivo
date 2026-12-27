/** Một hình dấu. Thay logo là thay nội dung file này. */
export interface MarkShape {
  viewBox: string;
  /**
   * Phần nằm trong thẻ `<svg>`. `id` đặt tên cho từng nét để làm chuyển động: `brand/mark.css` chỉ tìm
   * phần cuối của tên. Nét tô bằng `--mark-back`, `--mark-ink` và `--mark-edge` thì dùng được bản một màu.
   */
  markup: (id: (part: string) => string) => string;
}

const drawing = (width: number) => (id: (part: string) => string) =>
  `<rect id="${id('back')}" x="1" y="1" width="30" height="30" rx="8" style="fill:var(--mark-back);stroke:var(--mark-edge);stroke-width:2"/>` +
  `<g id="${id('arrow')}" style="fill:none;stroke:var(--mark-ink);stroke-width:${width};stroke-linecap:round;stroke-linejoin:round">` +
  `<path id="${id('shaft')}" d="M10 22 22 10" pathLength="1"/>` +
  `<path id="${id('head')}" d="M13 10h9v9" pathLength="1"/>` +
  `</g>`;

/** Bản `small` dành cho cỡ 16 px, nét dày hơn để còn đọc được. */
export const MARK: { full: MarkShape; small: MarkShape } = {
  full: { viewBox: '0 0 32 32', markup: drawing(3) },
  small: { viewBox: '0 0 32 32', markup: drawing(4.5) },
};
