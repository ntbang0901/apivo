import { describe, expect, it } from 'vitest';
import { fitting } from './fit';

const widths = [50, 80, 60, 90, 70];

describe('chia mục cho một hàng hẹp', () => {
  it('đủ chỗ thì hiện hết, không cần nút gom', () => {
    expect(fitting(widths, 350, 30, 0)).toEqual([0, 1, 2, 3, 4]);
  });

  it('thiếu chỗ thì giữ những mục đầu và chừa chỗ cho nút gom', () => {
    expect(fitting(widths, 230, 30, 0)).toEqual([0, 1, 2]);
  });

  it('mục đang mở luôn đứng trên hàng, ở đúng thứ tự của nó', () => {
    expect(fitting(widths, 230, 30, 4)).toEqual([0, 1, 4]);
    expect(fitting(widths, 40, 30, 3)).toEqual([3]);
  });
});
