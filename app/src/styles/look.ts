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
/** Every background text may sit on. */
export const BACKGROUNDS = ['surface', 'surface-2', 'surface-3', 'bg'];

/** Background vividness: window frame, then editor. */
const STRENGTH: Record<ThemeKind, Record<Tint, [frame: number, page: number]>> = {
  light: { none: [0, 0], soft: [0.02, 0], strong: [0.035, 0.008] },
  dark: { none: [0, 0], soft: [0.022, 0.014], strong: [0.045, 0.03] },
};

/** A color paler than this is almost gray, so backgrounds only tint that much. */
const VIVID = 0.06;

/**
 * Colors that change when a workspace has its own color. Status colors keep their hue so red still means
 * failure everywhere; they only darken when the new background makes them hard to read.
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
  // The high contrast theme needs true black; `#101010` misses 7:1 on some colors.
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
  // In the Ember theme the unsaved dot keeps the app's orange; other themes use the accent as the dot.
  if (base.unsaved === base.accent) colors.unsaved = strong;

  for (const [name, color] of Object.entries(base)) {
    if (!isInk(name)) continue;
    // As clear as the original on the new background, but need not exceed readable.
    const before = BACKGROUNDS.map((back) => contrast(color, token(back)));
    const least = Math.min(clear, ...before);
    const fixed = readable(color, backgrounds, toward, least);
    if (fixed !== color) colors[name] = fixed;
  }
  return colors;
}

/** The color of text and icons on a background. */
const isInk = (name: string) =>
  /^(text|method|syntax)/.test(name) || ['ok', 'warn', 'error', 'info'].includes(name);

function shifted(color: string, by: number): string {
  const lch: Lch = toLch(color);
  return toHex({ ...lch, light: Math.min(1, Math.max(0, lch.light + by)) });
}

const clearest = (back: string, inks: string[]) =>
  inks.toSorted((a, b) => contrast(b, back) - contrast(a, back))[0] ?? '#ffffff';

/** The most readable text color directly on a workspace's color. */
export const inkOn = (accent: string): string => clearest(accent, ['#ffffff', '#101010']);

/** Fixed rather than from the theme: "this color is easy to mistake for red" does not change with themes. */
const DANGER = '#c01f4a';

/** Red is the color of production and errors; a red workspace makes both stand out less. */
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

/**
 * Calls `follower` whenever the window's colors change, for things drawing with colors read from the page.
 */
export function onRepaint(follower: Follower): () => void {
  followers.add(follower);
  return () => followers.delete(follower);
}

export const wornTheme = (): Theme => theme;

/** `isPreview` means previewing, after which the old theme returns. */
export function wearTheme(next: Theme, isPreview = false): void {
  theme = next;
  document.documentElement.dataset.theme = next.id;
  repaint(isPreview);
}

/** Dresses the whole window in the workspace color. `null` returns to the theme's colors. */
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
  // Three `:root`s to beat the theme's colors and the `:root:not([data-theme])` selector.
  const rule = (colors: Tokens) =>
    `:root:root:root {${Object.entries(colors)
      .map(([name, color]) => `--${name}:${color}`)
      .join(';')}}`;
  style.textContent = [
    rule(colorsFor(look, theme)),
    // The rule above also overrides the theme's high contrast additions, so they have to be restated here.
    `@media (prefers-contrast: more) {${rule({
      ...theme.moreContrast,
      ...colorsFor(look, theme, true),
    })}}`,
  ].join('\n');
}

// The increase contrast switch changes colors in CSS at once, while self-drawn things have to be told.
window.matchMedia?.('(prefers-contrast: more)')?.addEventListener('change', () => repaint(false));
