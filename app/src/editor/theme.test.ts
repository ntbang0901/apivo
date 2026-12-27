import { describe, expect, it } from 'vitest';
import { contrast } from '@/styles/color';
import { THEMES } from '@/styles/themes';
import { MATCH_TINT } from './theme';

/** `color-mix` trong sRGB của `share` phần trăm màu `top` trên nền `back`. */
const mixed = (top: string, back: string, share: number) =>
  `#${[1, 3, 5]
    .map((at) => {
      const part = (hex: string) => Number.parseInt(hex.slice(at, at + 2), 16);
      const value = Math.round((part(top) * share + part(back) * (100 - share)) / 100);
      return value.toString(16).padStart(2, '0');
    })
    .join('')}`;

describe('chỗ khớp của ô tìm', () => {
  it.each(THEMES.map((theme) => [theme.id, theme] as const))(
    'chữ vẫn đọc được trên nền của nó ở theme %s',
    (_, { colors }) => {
      const inks = Object.keys(colors).filter((name) => /^(syntax|code)-|^text$/.test(name));
      const back = mixed(colors.warn ?? '', colors.surface ?? '', MATCH_TINT);
      const weak = inks.filter((ink) => contrast(colors[ink] ?? '', back) < 4.5);
      expect(weak).toEqual([]);
      // Chỗ đang đứng đổi chữ sang màu nền trên nền màu cảnh báo.
      expect(contrast(colors.surface ?? '', colors.warn ?? '')).toBeGreaterThanOrEqual(4.5);
    },
  );
});
