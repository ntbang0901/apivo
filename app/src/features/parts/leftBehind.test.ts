import { describe, expect, it } from 'vitest';
import { leftBehind } from './leftBehind';

describe('những gì không theo sang chỗ mới', () => {
  it('nói file định nghĩa nào được giữ bản ở nơi nhận', () => {
    expect(leftBehind([], 0, ['proto/shop.proto'])).toBe(
      'The destination already has proto/shop.proto with different content, so its copy was kept. Check the items that use it.',
    );
    expect(leftBehind([], 0, [])).toBeUndefined();
  });
});
