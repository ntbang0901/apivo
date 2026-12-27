import { expect, test } from 'vitest';
import { gridStep } from './gridStep';

// Lưới năm ô, ba cột:
//   0 1 2
//   3 4
test('trái phải đi vòng, lên xuống đi theo cột', () => {
  expect(gridStep('ArrowRight', 4, 5, 3)).toBe(0);
  expect(gridStep('ArrowLeft', 0, 5, 3)).toBe(4);
  expect(gridStep('ArrowDown', 1, 5, 3)).toBe(4);
  expect(gridStep('ArrowUp', 4, 5, 3)).toBe(1);
  expect([gridStep('Home', 3, 5, 3), gridStep('End', 0, 5, 3)]).toEqual([0, 4]);
});

test('hàng cuối thiếu ô thì vẫn xuống tới được, ở mép thì đứng yên', () => {
  expect(gridStep('ArrowDown', 2, 5, 3)).toBe(4);
  expect(gridStep('ArrowDown', 4, 5, 3)).toBe(4);
  expect(gridStep('ArrowUp', 2, 5, 3)).toBe(2);
  expect(gridStep('Enter', 2, 5, 3)).toBeNull();
});
