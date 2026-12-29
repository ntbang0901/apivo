import { describe, expect, it } from 'vitest';
import { fitting } from './fit';

const widths = [50, 80, 60, 90, 70];

describe('fitting sections into a narrow row', () => {
  it('with room everything shows and there is no overflow button', () => {
    expect(fitting(widths, 350, 30, 0)).toEqual([0, 1, 2, 3, 4]);
  });

  it('short of room it keeps the first sections and room for the overflow button', () => {
    expect(fitting(widths, 230, 30, 0)).toEqual([0, 1, 2]);
  });

  it('the open section is always on the row, in its proper order', () => {
    expect(fitting(widths, 230, 30, 4)).toEqual([0, 1, 4]);
    expect(fitting(widths, 40, 30, 3)).toEqual([3]);
  });
});
