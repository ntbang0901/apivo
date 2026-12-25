import { afterEach, describe, expect, it } from 'vitest';
import { ACCENTS } from './accents';
import { contrast, toHex, toLch } from './color';
import { BACKGROUNDS, BASE, colorsFor, looksLikeDanger, type Theme, wearLook } from './look';

const THEMES: Theme[] = ['light', 'dark'];
const TINTS = ['none', 'soft', 'strong'] as const;
/** Những màu người dùng có thể chọn mà không ai nên để nguyên. */
const EXTREMES = [
  '#ffffff',
  '#000000',
  '#ffff00',
  '#fffde0',
  '#808080',
  '#ff0000',
  '#0000ff',
  '#00ff00',
];
const every = [...ACCENTS.map(({ value }) => value), ...EXTREMES].flatMap((accent) =>
  THEMES.flatMap((theme) => TINTS.map((tint) => ({ accent, theme, tint }))),
);

afterEach(() => wearLook(null));

describe('màu riêng của workspace', () => {
  it('đọc được màu gốc từ tokens.css', () => {
    expect(BASE.light).toMatchObject({ surface: '#ffffff', accent: '#3b5bdb' });
    expect(BASE.dark.surface).toBe('#1a1e26');
  });

  it('đổi qua lại giữa hai cách ghi mà không lệch màu', () => {
    for (const color of [...EXTREMES, '#3b5bdb', '#0e7478'])
      expect(toHex(toLch(color))).toBe(color);
  });

  it.each(every)('$accent, nền $theme, mức $tint: màu nhấn luôn đọc được', (look) => {
    const { theme } = look;
    const all = { ...BASE[theme], ...colorsFor(look, theme) } as Record<string, string>;
    const on = (ink: string, back: string) => contrast(all[ink] ?? '', all[back] ?? '');
    for (const back of [...BACKGROUNDS, 'accent-soft']) {
      expect(on('accent', back), `accent trên ${back}`).toBeGreaterThanOrEqual(4.5);
    }
    expect(on('on-accent', 'accent')).toBeGreaterThanOrEqual(4.5);
    expect(on('on-accent', 'accent-hover')).toBeGreaterThanOrEqual(4.5);
    for (const back of [...BACKGROUNDS, 'accent-soft', 'selection']) {
      expect(on('text', back), `text trên ${back}`).toBeGreaterThanOrEqual(7);
    }
  });

  it.each(every)('$accent, nền $theme, mức $tint: chữ khác không khó đọc hơn trước', (look) => {
    const { theme } = look;
    const base = BASE[theme];
    const all = { ...base, ...colorsFor(look, theme) } as Record<string, string>;
    const inks = Object.keys(base).filter((name) =>
      /^(text|method|syntax|ok$|warn$|error$|info$)/.test(name),
    );
    for (const ink of inks) {
      const worst = (from: Record<string, string>) =>
        Math.min(...BACKGROUNDS.map((back) => contrast(from[ink] ?? '', from[back] ?? '')));
      expect(worst(all), ink).toBeGreaterThanOrEqual(Math.min(4.5, worst(base)) - 0.02);
    }
  });

  it('màu đủ rõ thì giữ đúng màu người dùng chọn, màu quá nhạt thì đậm lên', () => {
    const plain = { tint: 'none' as const };
    expect(colorsFor({ ...plain, accent: '#7a1fa2' }, 'light').accent).toBe('#7a1fa2');
    expect(colorsFor({ ...plain, accent: '#fffde0' }, 'light').accent).not.toBe('#fffde0');
  });

  it('đỏ vẫn là đỏ: màu báo lỗi giữ nguyên sắc', () => {
    for (const { accent, tint, theme } of every) {
      const error = colorsFor({ accent, tint }, theme).error ?? BASE[theme].error ?? '';
      expect(Math.abs(toLch(error).hue - toLch(BASE[theme].error ?? '').hue)).toBeLessThan(0.1);
    }
  });

  it('nhắc khi màu chọn gần với đỏ của Production', () => {
    expect(looksLikeDanger('#e5484d')).toBe(true);
    expect(ACCENTS.filter(({ value }) => looksLikeDanger(value))).toEqual([]);
  });

  it('khoác lên cả hai nền, và cởi ra là về như cũ', () => {
    wearLook({ accent: '#0f8f8c', tint: 'soft' });
    const css = document.getElementById('workspace-look')?.textContent ?? '';
    expect(css).toContain(':root:root {--');
    expect(css).toContain("[data-theme='dark']");
    wearLook({ accent: '', tint: 'none' });
    expect(document.getElementById('workspace-look')).toBeNull();
  });
});
