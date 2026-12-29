import { describe, expect, it } from 'vitest';
import { leftBehind } from './leftBehind';

describe('what does not carry over to the new place', () => {
  it('says which definition files keep the copy at the destination', () => {
    expect(leftBehind([], 0, ['proto/shop.proto'])).toBe(
      'The destination already has proto/shop.proto with different content, so its copy was kept. Check the items that use it.',
    );
    expect(leftBehind([], 0, [])).toBeUndefined();
  });
});
