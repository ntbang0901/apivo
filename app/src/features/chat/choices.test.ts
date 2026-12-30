import { expect, test } from 'vitest';
import { typing } from './choices';

test('a mention or a command is found where the caret is', () => {
  expect(typing('why @ord', 8)).toEqual({ sign: '@', query: 'ord' });
  expect(typing('@', 1)).toEqual({ sign: '@', query: '' });
  expect(typing('/rev', 4)).toEqual({ sign: '/', query: 'rev' });
  expect(typing('mail@shop.vn', 12)).toBeNull();
  expect(typing('see /etc', 8)).toBeNull();
  expect(typing('/review this', 12)).toBeNull();
});
