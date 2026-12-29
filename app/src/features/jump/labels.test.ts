import { describe, expect, it } from 'vitest';
import { letterOf, makeLabels } from './labels';

describe('jump labels', () => {
  it.each([1, 5, 13, 14, 40, 169, 170, 400])(
    '%i labels: enough, unique, none a prefix of another',
    (count) => {
      const labels = makeLabels(count);
      expect(labels).toHaveLength(count);
      expect(new Set(labels).size).toBe(count);
      const starts = labels.filter((one) =>
        labels.some((two) => two !== one && two.startsWith(one)),
      );
      expect(starts).toEqual([]);
    },
  );

  it('few get one letter, many still keep some one-letter labels for common places', () => {
    expect(makeLabels(13).every(({ length }) => length === 1)).toBe(true);
    expect(
      makeLabels(60)
        .slice(0, 5)
        .every(({ length }) => length === 1),
    ).toBe(true);
    expect(makeLabels(169).every(({ length }) => length <= 2)).toBe(true);
  });

  it('avoids letters the Vietnamese input method captures', () => {
    expect(makeLabels(400).join('')).not.toMatch(/[ADEOWSFRXJZ]/);
  });

  it('reads physical keys, whatever letter the input method produces', () => {
    expect(letterOf({ code: 'KeyH' })).toBe('H');
    expect(letterOf({ code: 'Digit1' })).toBeNull();
  });
});
