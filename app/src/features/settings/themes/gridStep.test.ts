import { expect, test } from 'vitest';
import { gridStep } from './gridStep';

// A grid of five cells in three columns: 0 1 2 3 4
test('left and right wrap around, up and down follow the column', () => {
  expect(gridStep('ArrowRight', 4, 5, 3)).toBe(0);
  expect(gridStep('ArrowLeft', 0, 5, 3)).toBe(4);
  expect(gridStep('ArrowDown', 1, 5, 3)).toBe(4);
  expect(gridStep('ArrowUp', 4, 5, 3)).toBe(1);
  expect([gridStep('Home', 3, 5, 3), gridStep('End', 0, 5, 3)]).toEqual([0, 4]);
});

test('a short last row is still reached downward, and edges stay put', () => {
  expect(gridStep('ArrowDown', 2, 5, 3)).toBe(4);
  expect(gridStep('ArrowDown', 4, 5, 3)).toBe(4);
  expect(gridStep('ArrowUp', 2, 5, 3)).toBe(2);
  expect(gridStep('Enter', 2, 5, 3)).toBeNull();
});
