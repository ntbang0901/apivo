import { describe, expect, it } from 'vitest';
import { setLanguage } from '.';
import { formatBytes, formatMs } from './units';

describe('sizes and durations', () => {
  it('switches unit by size and keeps three significant digits', () => {
    expect(formatBytes(0)).toBe('0 B');
    expect(formatBytes(1023)).toBe('1,023 B');
    expect(formatBytes(1536)).toBe('1.5 KB');
    expect(formatBytes(250 * 1024)).toBe('250 KB');
    expect(formatBytes(12.34 * 1024 ** 2)).toBe('12.3 MB');
    expect(formatBytes(3 * 1024 ** 3)).toBe('3 GB');
  });

  it('keeps very short spans readable and turns long ones into seconds and minutes', () => {
    expect(formatMs(0.42)).toBe('0.42 ms');
    expect(formatMs(8.26)).toBe('8.3 ms');
    expect(formatMs(126.4)).toBe('126 ms');
    expect(formatMs(1250)).toBe('1.25 s');
    expect(formatMs(65_000)).toBe('1 min 5 s');
  });

  it('writes numbers the Vietnamese way when the app is in Vietnamese', () => {
    setLanguage('vi');
    expect([formatBytes(1536), formatMs(0.42)]).toEqual(['1,5 KB', '0,42 ms']);
    setLanguage('en');
  });
});
