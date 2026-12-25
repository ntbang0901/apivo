import { describe, expect, it } from 'vitest';
import { formatBytes, formatMs } from './units';

describe('dung lượng và thời gian', () => {
  it('đổi đơn vị theo độ lớn, giữ ba chữ số có nghĩa', () => {
    expect(formatBytes(0)).toBe('0 B');
    expect(formatBytes(1023)).toBe('1.023 B');
    expect(formatBytes(1536)).toBe('1,5 KB');
    expect(formatBytes(250 * 1024)).toBe('250 KB');
    expect(formatBytes(12.34 * 1024 ** 2)).toBe('12,3 MB');
    expect(formatBytes(3 * 1024 ** 3)).toBe('3 GB');
  });

  it('chặng rất ngắn vẫn đọc được, chặng dài thì đổi sang giây và phút', () => {
    expect(formatMs(0.42)).toBe('0,42 ms');
    expect(formatMs(8.26)).toBe('8,3 ms');
    expect(formatMs(126.4)).toBe('126 ms');
    expect(formatMs(1250)).toBe('1,25 s');
    expect(formatMs(65_000)).toBe('1 phút 5 s');
  });
});
