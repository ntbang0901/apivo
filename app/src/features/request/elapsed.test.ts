import { afterEach, beforeEach, expect, test } from 'vitest';
import { setLanguage } from '@/i18n';
import { elapsed } from './elapsed';

beforeEach(() => setLanguage('en'));
afterEach(() => setLanguage('en'));

test('whole seconds still have a tenth, so the text does not grow and shrink', () => {
  expect([-5, 0, 4_900, 5_000, 5_100, 9_940].map(elapsed)).toEqual([
    '0.0 s',
    '0.0 s',
    '4.9 s',
    '5.0 s',
    '5.1 s',
    '9.9 s',
  ]);
});

test('a long wait counts seconds, then minutes', () => {
  expect([9_960, 26_900, 59_999, 60_000, 65_400, 754_000].map(elapsed)).toEqual([
    '10 s',
    '26 s',
    '59 s',
    '1:00',
    '1:05',
    '12:34',
  ]);
});
