/**
 * Tên app biến thành dấu: chữ v xoay một phần tư vòng thành `>`, chữ o nở thành ô cam, "api" thu vào
 * và tan. Không dùng React, vì khung đầu tiên nằm trong `index.html`.
 */
import { GLYPHS } from './glyphs.ts';
import { SHAPES } from './namingShapes.ts';
import { INK, MARK, LETTER_SCALE as SCALE, STAGE_TILE as SIDE, TILE } from './shape.ts';

const VIEW = { x: 150, y: 16, width: 420, height: 208 };
export const VIEW_BOX = `${VIEW.x} ${VIEW.y} ${VIEW.width} ${VIEW.height}`;
const CENTER = { x: VIEW.x + VIEW.width / 2, y: VIEW.y + VIEW.height / 2 };
/** Một chữ rộng 60, và năm chữ đứng quanh giữa khung. */
const STEP = 60 * SCALE;
const place = (at: number) => CENTER.x + (at - 2) * STEP;

/** Khung vẽ rộng bao nhiêu để ô cam ở khung hình cuối đúng `tile` px. */
export const stageSize = (tile: number) => ({
  width: Math.round((tile * VIEW.width) / SIDE),
  height: Math.round((tile * VIEW.height) / SIDE),
});

const within = (value: number) => Math.min(1, Math.max(0, value));
const eased = (x: number) => (x < 0.5 ? 4 * x * x * x : 1 - (-2 * x + 2) ** 3 / 2);
/** Phần đã đi được của một việc bắt đầu ở `from` và xong ở `to`. */
const span = (t: number, from: number, to: number) => eased(within((t - from) / (to - from)));
const mix = (from: number, to: number, part: number) => from + (to - from) * part;
/** Từ màu chữ xung quanh chuyển dần sang `color`. */
const tinted = (color: string, part: number) =>
  `color-mix(in srgb, ${color} ${Math.round(part * 100)}%, currentColor)`;

/** `list` là các cặp x, y nối tiếp nhau. */
const at = (list: readonly number[], i: number) =>
  [list[2 * i] ?? 0, list[2 * i + 1] ?? 0] as const;

function outline(list: readonly number[], point: (x: number, y: number, i: number) => number[]) {
  const points = Array.from({ length: list.length / 2 }, (_, i) =>
    point(...at(list, i), i)
      .map((one) => one.toFixed(2))
      .join(' '),
  );
  return `M${points.join('L')}Z`;
}

type Frame = Record<'a' | 'p' | 'i' | 'o' | 'v', Record<string, string>>;

/** Thuộc tính của từng phần lúc `t`, đi từ 0 (tên) tới 1 (dấu). */
function frame(t: number): Frame {
  const letter = (name: 'a' | 'p' | 'i', index: number) => {
    const gone = span(t, 0.02 * index, 0.62 + 0.02 * index);
    const from = place(index);
    const x = mix(from, CENTER.x + (from - CENTER.x) * 0.3, gone);
    return {
      d: GLYPHS[name],
      transform: `translate(${x.toFixed(2)} ${CENTER.y}) scale(${(SCALE * mix(1, 0.55, gone)).toFixed(3)}) translate(-30 27.5)`,
      opacity: (1 - within((gone - 0.25) / 0.45)).toFixed(3),
      style: 'fill:currentColor',
    };
  };

  const grown = span(t, 0.02, 0.74);
  const filled = span(t, 0, 0.4);
  const oAt = mix(place(4), CENTER.x, grown);
  const outer = outline(SHAPES.outer, (x, y, i) => {
    const [tx, ty] = at(SHAPES.tile, i);
    return [oAt + mix(x, tx, grown), CENTER.y + mix(y, ty, grown)];
  });
  const hole =
    filled < 1
      ? outline(SHAPES.inner, (x, y) => [oAt + x * (1 - filled), CENTER.y + y * (1 - filled)])
      : '';

  const turned = span(t, 0, 0.94);
  const angle = (-Math.PI / 2) * turned;
  const [cos, sin] = [Math.cos(angle), Math.sin(angle)];
  const vx = mix(place(3), CENTER.x, turned);
  // Chữ v nhấc nhẹ lên trong lúc xoay.
  const vy = CENTER.y - Math.sin(Math.PI * turned) * 10;
  const stroke = outline(SHAPES.v, (x, y, i) => {
    // Đích là nét cọ đã xoay ngược một phần tư vòng, để hết vòng xoay thì nó về đúng chiều.
    const [mx, my] = at(SHAPES.mark, i);
    const [px, py] = [mix(x, -my, turned), mix(y, mx, turned)];
    return [vx + px * cos - py * sin, vy + px * sin + py * cos];
  });

  return {
    a: letter('a', 0),
    p: letter('p', 1),
    i: letter('i', 2),
    o: {
      d: outer + hole,
      'fill-rule': 'evenodd',
      style: `fill:${tinted(TILE, within(t / 0.32))}`,
    },
    v: { d: stroke, style: `fill:${tinted(INK, within((t - 0.4) / 0.2))}` },
  };
}

const written = (attributes: Record<string, string>) =>
  Object.entries(attributes)
    .map(([name, value]) => ` ${name}="${value}"`)
    .join('');

/**
 * Phần nằm trong thẻ `<svg>` ở khung `t`. Hết chuyển động thì dấu thật thế chỗ các đa giác, và nếu
 * `writing` thì nó viết nét tiếp để báo vẫn đang chờ.
 */
export function namingMarkup(
  id: (part: string) => string,
  { t = 0, writing = false }: { t?: number; writing?: boolean } = {},
): string {
  const moving = Object.entries(frame(t))
    .map(([part, attributes]) => `<path data-part="${part}"${written(attributes)}/>`)
    .join('');
  // Thuộc tính `display`, không phải `style`, để CSS cho người giảm chuyển động đè lên được.
  const hidden = (isHidden: boolean) => (isHidden ? ' display="none"' : '');
  return (
    `<g data-part="moving"${hidden(t >= 1)}>${moving}</g>` +
    `<g data-part="landed"${hidden(t < 1)} transform="translate(${CENTER.x - SIDE / 2} ${CENTER.y - SIDE / 2}) scale(${SIDE / 32})">` +
    `${MARK.full.markup(id, { writing })}</g>`
  );
}

function show(stage: Element, t: number): void {
  const part = (name: string) => stage.querySelector<SVGElement>(`[data-part="${name}"]`);
  for (const [name, attributes] of Object.entries(frame(t))) {
    for (const [key, value] of Object.entries(attributes)) part(name)?.setAttribute(key, value);
  }
  part('moving')?.setAttribute('display', t < 1 ? 'inline' : 'none');
  part('landed')?.setAttribute('display', t < 1 ? 'none' : 'inline');
}

/** Đứng ở tên chừng này ms để còn đọc được. */
export const HOLD = 300;
/** Đi từ tên tới dấu mất chừng này ms. */
export const MORPH = 1100;

/**
 * Chạy chuyển động trên khung vẽ do `namingMarkup` viết. `wait` âm là đã chạy được chừng ấy ms rồi, đi
 * tiếp từ đó. Gọi hàm trả về là dừng ở khung đang đứng.
 */
export function playNaming(stage: Element, wait: number = HOLD): () => void {
  if (window.matchMedia?.('(prefers-reduced-motion: reduce)').matches) {
    show(stage, 1);
    return () => {};
  }
  let next = 0;
  const timer = setTimeout(() => {
    const from = performance.now() + Math.min(0, wait);
    const step = () => {
      const t = within((performance.now() - from) / MORPH);
      show(stage, t);
      if (t < 1) next = requestAnimationFrame(step);
    };
    next = requestAnimationFrame(step);
  }, wait);
  return () => {
    clearTimeout(timer);
    cancelAnimationFrame(next);
  };
}
