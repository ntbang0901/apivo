import { describe, expect, it } from 'vitest';
import { contrast } from '@/styles/color';
import { THEMES } from '@/styles/themes';
import { MATCH, MATCH_INK, MATCH_TINT } from './theme';

/** `color-mix` in sRGB of `share` percent of `top` over `back`. */
const mixed = (top: string, back: string, share: number) =>
  `#${[1, 3, 5]
    .map((at) => {
      const part = (hex: string) => Number.parseInt(hex.slice(at, at + 2), 16);
      const value = Math.round((part(top) * share + part(back) * (100 - share)) / 100);
      return value.toString(16).padStart(2, '0');
    })
    .join('')}`;

describe('the find box match', () => {
  it.each(THEMES.map((theme) => [theme.id, theme] as const))(
    'text stays readable on its background in theme %s',
    (_, { colors }) => {
      const back = mixed(MATCH, colors.surface ?? '', MATCH_TINT);
      expect(contrast(colors.text ?? '', back)).toBeGreaterThanOrEqual(4.5);
    },
  );

  it('text on the current match stands out clearly on the yellow', () => {
    expect(contrast(MATCH_INK, MATCH)).toBeGreaterThanOrEqual(7);
  });
});
