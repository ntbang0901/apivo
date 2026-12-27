import { describe, expect, it } from 'vitest';
import { leftBehind } from './leftBehind';

describe('những gì không theo sang chỗ mới', () => {
  it('nói file định nghĩa nào được giữ bản ở nơi nhận', () => {
    expect(leftBehind([], 0, ['proto/shop.proto'])).toBe(
      'Nơi nhận đã có proto/shop.proto với nội dung khác nên giữ bản ở đó, hãy kiểm lại những mục dùng chúng.',
    );
    expect(leftBehind([], 0, [])).toBeUndefined();
  });
});
