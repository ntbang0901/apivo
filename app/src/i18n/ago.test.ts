import { expect, test } from 'vitest';
import { formatAgo } from './ago';

const now = new Date(2026, 4, 20, 10, 30).getTime();
const at = (...parts: [number, number, number, number?, number?]) => new Date(...parts).getTime();

test.each([
  ['just now', now - 5_000, 'now'],
  ['the machine clock went backwards', now + 60_000, 'now'],
  ['a few minutes', now - 5 * 60_000, '5 minutes ago'],
  ['the same day', at(2026, 4, 20, 8, 0), '2 hours ago'],
  ['the evening before', at(2026, 4, 19, 23, 50), 'yesterday'],
  ['this week', at(2026, 4, 16, 9), '4 days ago'],
  ['long ago', at(2025, 11, 2), 'Dec 2, 2025'],
])('%s', (_, when, words) => {
  expect(formatAgo(when, now)).toBe(words);
});
