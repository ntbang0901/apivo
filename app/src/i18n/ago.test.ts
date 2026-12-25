import { expect, test } from 'vitest';
import { formatAgo } from './ago';

const now = new Date(2026, 4, 20, 10, 30).getTime();
const at = (...parts: [number, number, number, number?, number?]) => new Date(...parts).getTime();

test.each([
  ['vừa xong', now - 5_000, 'bây giờ'],
  ['đồng hồ của máy chạy lùi', now + 60_000, 'bây giờ'],
  ['vài phút', now - 5 * 60_000, '5 phút trước'],
  ['cùng ngày', at(2026, 4, 20, 8, 0), '2 giờ trước'],
  ['tối hôm trước', at(2026, 4, 19, 23, 50), 'Hôm qua'],
  ['trong tuần', at(2026, 4, 16, 9), '4 ngày trước'],
  ['đã lâu', at(2025, 11, 2), '2 thg 12, 2025'],
])('%s', (_, when, words) => {
  expect(formatAgo(when, now)).toBe(words);
});
