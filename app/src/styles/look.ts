import type { Look, Tint } from '@/engine/api';
import { contrast, type Lch, readable, recolor, toHex, toLch } from './color';
import { type Theme, type ThemeKind, themeOr } from './themes';

type Tokens = Record<string, string>;

const FRAME = [
  'bg',
  'surface-3',
  'border',
  'border-strong',
  'hover',
  'selected',
  'selected-hover',
  'button',
  'button-hover',
];
const PAGE = ['surface', 'surface-2'];
/** Mọi nền có thể có chữ nằm trên. */
export const BACKGROUNDS = ['surface', 'surface-2', 'surface-3', 'bg'];

/** Độ rực của nền: khung cửa sổ, rồi tới khung soạn. */
const STRENGTH: Record<ThemeKind, Record<Tint, [frame: number, page: number]>> = {
  light: { none: [0, 0], soft: [0.02, 0], strong: [0.035, 0.008] },
  dark: { none: [0, 0], soft: [0.022, 0.014], strong: [0.045, 0.03] },
};

/** Màu nhạt hơn mức này gần như là xám, nên nền cũng chỉ ngả màu theo chừng đó. */
const VIVID = 0.06;

/**
 * Những màu phải đổi khi workspace có màu riêng. Các màu báo trạng thái giữ nguyên sắc, để đỏ vẫn là
 * hỏng ở mọi workspace; chúng chỉ đậm lên khi nền mới làm chúng khó đọc.
 */
export function colorsFor({ accent, tint }: Look, theme: Theme, isMoreContrast = false): Tokens {
  const { kind, highContrast } = theme;
  const base = isMoreContrast ? { ...theme.colors, ...theme.moreContrast } : theme.colors;
  const clear = highContrast ? 7 : 4.5;
  const own = toLch(accent);
  const share = Math.min(1, own.chroma / VIVID);
  const token = (name: string) => base[name] ?? '#000000';
  const tinted = (name: string, chroma: number) => recolor(token(name), own.hue, chroma * share);

  const colors: Tokens = {};
  const [frame, page] = STRENGTH[kind][tint];
  if (frame) for (const name of FRAME) colors[name] = tinted(name, frame);
  if (page) for (const name of PAGE) colors[name] = tinted(name, page);
  colors['accent-soft'] = tinted('accent-soft', kind === 'light' ? 0.028 : 0.06);
  colors.selection = tinted('selection', kind === 'light' ? 0.055 : 0.09);

  const toward = kind === 'light' ? 'dark' : 'light';
  const backgrounds = BACKGROUNDS.map((name) => colors[name] ?? token(name));
  const strong = readable(accent, [...backgrounds, colors['accent-soft']], toward, clear);
  const step = kind === 'light' ? -0.04 : 0.04;
  const hover = shifted(strong, step);
  // Theme tương phản cao cần đen thật, `#101010` không đủ 7:1 trên vài màu.
  const inks = highContrast ? ['#ffffff', '#000000'] : ['#ffffff', token('on-accent'), '#101010'];
  const onAccent = clearest(strong, inks);
  Object.assign(colors, {
    accent: strong,
    focus: strong,
    'accent-hover': hover,
    'on-accent': onAccent,
    'accent-fill': strong,
    'accent-fill-hover': hover,
    'accent-fill-active': shifted(strong, step * 2),
    'on-accent-fill': onAccent,
    highlight: strong,
    'on-highlight': onAccent,
  });
  // Ở theme Cam, chấm chưa lưu giữ màu cam của app; theme khác lấy màu nhấn làm chấm.
  if (base.unsaved === base.accent) colors.unsaved = strong;

  for (const [name, color] of Object.entries(base)) {
    if (!isInk(name)) continue;
    // Màu gốc rõ tới đâu thì trên nền mới cũng phải rõ tới đó, nhưng không cần hơn mức dễ đọc.
    const before = BACKGROUNDS.map((back) => contrast(color, token(back)));
    const least = Math.min(clear, ...before);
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

/** Cố định, không lấy theo theme: câu "màu này dễ nhầm với đỏ" không đổi khi đổi theme. */
const DANGER = '#c01f4a';

/** Đỏ là màu của môi trường chạy thật và của lỗi; workspace mang màu đỏ làm hai thứ đó bớt nổi. */
export function looksLikeDanger(accent: string): boolean {
  const { chroma, hue } = toLch(accent);
  const gap = Math.abs(hue - toLch(DANGER).hue);
  return chroma > 0.1 && Math.min(gap, 2 * Math.PI - gap) < 0.3;
}

const ID = 'workspace-look';
let theme = themeOr('', 'light');
let look: Look | null = null;

type Follower = (isPreview: boolean) => void;
const followers = new Set<Follower>();

/** Gọi `follower` mỗi khi màu của cửa sổ đổi, cho những thứ tự vẽ bằng màu đọc từ trang. */
export function onRepaint(follower: Follower): () => void {
  followers.add(follower);
  return () => followers.delete(follower);
}

export const wornTheme = (): Theme => theme;

/** `isPreview` là đang xem thử, rồi sẽ trả lại theme cũ. */
export function wearTheme(next: Theme, isPreview = false): void {
  theme = next;
  document.documentElement.dataset.theme = next.id;
  repaint(isPreview);
}

/** Khoác màu của workspace lên cả cửa sổ. `null` là về màu của theme. */
export function wearLook(next: Look | null): void {
  look = next;
  repaint(false);
}

function repaint(isPreview: boolean): void {
  writeLook();
  for (const follower of followers) follower(isPreview);
}

function writeLook(): void {
  const known = document.getElementById(ID);
  if (!look?.accent) {
    known?.remove();
    return;
  }
  const style = known ?? document.head.appendChild(document.createElement('style'));
  style.id = ID;
  // Ba lần `:root` để thắng màu của theme và cả bộ chọn `:root:not([data-theme])`.
  const rule = (colors: Tokens) =>
    `:root:root:root {${Object.entries(colors)
      .map(([name, color]) => `--${name}:${color}`)
      .join(';')}}`;
  style.textContent = [
    rule(colorsFor(look, theme)),
    // Luật trên đè cả phần tăng tương phản của theme, nên phần đó phải được nói lại đủ ở đây.
    `@media (prefers-contrast: more) {${rule({
      ...theme.moreContrast,
      ...colorsFor(look, theme, true),
    })}}`,
  ].join('\n');
}

// Công tắc tăng tương phản đổi màu ngay trong CSS, còn những thứ tự vẽ thì phải được báo.
window.matchMedia?.('(prefers-contrast: more)')?.addEventListener('change', () => repaint(false));
