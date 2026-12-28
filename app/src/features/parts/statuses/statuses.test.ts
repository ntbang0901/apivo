import { describe, expect, it } from 'vitest';
import { explainStatus } from '.';

const range = (from: number, to: number) =>
  Array.from({ length: to - from + 1 }, (_, index) => from + index);

describe('giải thích mã trạng thái', () => {
  it('có câu riêng cho mọi mã hay gặp', () => {
    const codes = [
      ...range(100, 103),
      ...range(200, 208),
      ...range(300, 305),
      ...[307, 308],
      ...range(400, 418),
      ...[...range(421, 426), 428, 429, 431, 451, 499],
      ...range(500, 508),
      ...[510, 511],
      ...range(520, 526),
    ];
    const general = [199, 299, 399, 498, 599].map(explainStatus);
    const texts = codes.map(explainStatus);
    expect(codes.filter((_, index) => general.includes(texts[index] ?? ''))).toEqual([200]);
    expect(new Set(texts).size).toBe(codes.length);
  });

  it('mã lạ thì hiểu theo chữ số đầu, ngoài chuẩn thì nói rõ', () => {
    expect(explainStatus(499 + 100)).toContain('The server failed');
    expect(explainStatus(999)).toContain('not part of the HTTP standard');
  });
});
