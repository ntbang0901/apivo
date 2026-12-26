import type { Look, Tint } from '@/engine/api';
import { contrast, type Lch, readable, recolor, toHex, toLch } from './color';
import source from './tokens.css?raw';

export type Theme = 'light' | 'dark';
type Tokens = Record<string, string>;

/** Màu gốc của app, đọc từ chính `tokens.css` để hai nơi không thể lệch nhau. */
export const BASE: Record<Theme, Tokens> = {
  light: readTokens(':root {'),
  dark: readTokens(":root[data-theme='dark'] {"),
};

function readTokens(start: string): Tokens {
  const from = source.indexOf(start);
  const block = source.slice(from, source.indexOf('\n}', from));
  const found = [...block.matchAll(/--([\w-]+):\s*(#[0-9a-f]{6});/g)];
  return Object.fromEntries(found.map(([, name = '', color = '']) => [name, color]));
}

const FRAME = ['bg', 'surface-3', 'border', 'border-strong'];
const PAGE = ['surface', 'surface-2'];
/** Mọi nền có thể có chữ nằm trên. */
export const BACKGROUNDS = ['surface', 'surface-2', 'surface-3', 'bg'];

/** Độ rực của nền: khung cửa sổ, rồi tới khung soạn. */
const STRENGTH: Record<Theme, Record<Tint, [frame: number, page: number]>> = {
  light: { none: [0, 0], soft: [0.02, 0], strong: [0.035, 0.008] },
  dark: { none: [0, 0], soft: [0.022, 0.014], strong: [0.045, 0.03] },
};

/** Màu nhạt hơn mức này gần như là xám, nên nền cũng chỉ ngả màu theo chừng đó. */
const VIVID = 0.06;

/**
 * Những màu phải đổi khi workspace có màu riêng. Các màu báo trạng thái giữ nguyên sắc, để đỏ vẫn là
 * hỏng ở mọi workspace; chúng chỉ đậm lên khi nền mới làm chúng khó đọc.
 */
export function colorsFor({ accent, tint }: Look, theme: Theme): Tokens {
  const base = BASE[theme];
  const own = toLch(accent);
  const share = Math.min(1, own.chroma / VIVID);
  const token = (name: string) => base[name] ?? '#000000';
  const tinted = (name: string, chroma: number) => recolor(token(name), own.hue, chroma * share);

  const colors: Tokens = {};
  const [frame, page] = STRENGTH[theme][tint];
  if (frame) for (const name of FRAME) colors[name] = tinted(name, frame);
  if (page) for (const name of PAGE) colors[name] = tinted(name, page);
  colors['accent-soft'] = tinted('accent-soft', theme === 'light' ? 0.028 : 0.06);
  colors.selection = tinted('selection', theme === 'light' ? 0.055 : 0.09);

  const toward = theme === 'light' ? 'dark' : 'light';
  const backgrounds = BACKGROUNDS.map((name) => colors[name] ?? token(name));
  const strong = readable(accent, [...backgrounds, colors['accent-soft']], toward);
  colors.accent = strong;
  colors.focus = strong;
  colors['accent-hover'] = shifted(strong, theme === 'light' ? -0.04 : 0.04);
  colors['on-accent'] = clearest(strong, ['#ffffff', token('on-accent'), '#101010']);

  for (const [name, color] of Object.entries(base)) {
    if (!isInk(name)) continue;
    // Màu gốc rõ tới đâu thì trên nền mới cũng phải rõ tới đó, nhưng không cần hơn mức dễ đọc.
    const before = BACKGROUNDS.map((back) => contrast(color, token(back)));
    const least = Math.min(4.5, ...before);
    const fixed = readable(color, backgrounds, toward, least);
    if (fixed !== color) colors[name] = fixed;
  }
  return colors;
}

/** Màu của chữ và biểu tượng nằm trên nền. */
const isInk = (name: string) =>
  /^(text|method|syntax)/.test(name) || ['ok', 'warn', 'error', 'info'].includes(name);

function shifted(color: string, by: number): string {
  const lch: Lch = toLch(color);
  return toHex({ ...lch, light: Math.min(1, Math.max(0, lch.light + by)) });
}

const clearest = (back: string, inks: string[]) =>
  inks.toSorted((a, b) => contrast(b, back) - contrast(a, back))[0] ?? '#ffffff';

/** Màu chữ rõ nhất khi nằm thẳng trên màu của một workspace. */
export const inkOn = (accent: string): string => clearest(accent, ['#ffffff', '#101010']);

/** Đỏ là màu của môi trường chạy thật và của lỗi; workspace mang màu đỏ làm hai thứ đó bớt nổi. */
export function looksLikeDanger(accent: string): boolean {
  const { chroma, hue } = toLch(accent);
  const gap = Math.abs(hue - toLch(BASE.light.error ?? accent).hue);
  return chroma > 0.1 && Math.min(gap, 2 * Math.PI - gap) < 0.3;
}

const ID = 'workspace-look';

/** Khoác màu của workspace lên cả cửa sổ. `null` là về màu của app. */
export function wearLook(look: Look | null): void {
  const known = document.getElementById(ID);
  if (!look?.accent) {
    known?.remove();
    return;
  }
  const style = known ?? document.head.appendChild(document.createElement('style'));
  style.id = ID;
  // Chọn đích danh hai lần để thắng `tokens.css` dù file nào được nạp sau.
  style.textContent = [
    block(':root:root', colorsFor(look, 'light')),
    block(":root:root[data-theme='dark']", {
      ...onlyKeys(BASE.dark, colorsFor(look, 'light')),
      ...colorsFor(look, 'dark'),
    }),
  ].join('\n');
}

/** Màu chỉ phải sửa ở nền sáng thì ở nền tối phải trả về màu gốc của nền tối. */
const onlyKeys = (from: Tokens, like: Tokens): Tokens =>
  Object.fromEntries(Object.entries(from).filter(([name]) => name in like));

const block = (selector: string, colors: Tokens) =>
  `${selector} {${Object.entries(colors)
    .map(([name, color]) => `--${name}:${color}`)
    .join(';')}}`;
