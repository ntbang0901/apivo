import { describe, expect, it } from 'vitest';
import { letterOf, makeLabels } from './labels';

describe('nhãn để nhảy', () => {
  it.each([1, 5, 13, 14, 40, 169, 170, 400])(
    '%i nhãn: đủ, không trùng, không lẫn vào nhau',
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

  it('ít thì một chữ, nhiều thì vẫn còn vài nhãn một chữ cho chỗ hay dùng', () => {
    expect(makeLabels(13).every(({ length }) => length === 1)).toBe(true);
    expect(
      makeLabels(60)
        .slice(0, 5)
        .every(({ length }) => length === 1),
    ).toBe(true);
    expect(makeLabels(169).every(({ length }) => length <= 2)).toBe(true);
  });

  it('không dùng chữ mà bộ gõ tiếng Việt bắt lấy', () => {
    expect(makeLabels(400).join('')).not.toMatch(/[ADEOWSFRXJZ]/);
  });

  it('đọc theo phím vật lý, dù bộ gõ trả về chữ khác', () => {
    expect(letterOf({ code: 'KeyH' })).toBe('H');
    expect(letterOf({ code: 'Digit1' })).toBeNull();
  });
});
