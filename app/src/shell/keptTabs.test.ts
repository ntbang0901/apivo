import { expect, test } from 'vitest';
import { keptTabs, LINGER } from './keptTabs';

const MB = 1024 * 1024;

interface Case {
  mounted?: string;
  visible?: string;
  idle?: boolean;
  /** Tab đã khuất bao lâu. Không ghi là vừa mới. */
  away?: Record<string, number>;
  /** Những tab không phải request. */
  holding?: string;
}

/** `recent` đứng đầu là tab đang xem. Tab nào không ghi cỡ thì nhẹ. */
function kept(
  recent: string,
  sizes: Record<string, number> = {},
  { mounted = recent, visible = recent[0] ?? '', idle = false, away = {}, holding = '' }: Case = {},
): string {
  return keptTabs({
    recent: [...recent],
    mounted: new Set(mounted),
    visible: new Set(visible),
    weigh: (key) => sizes[key] ?? 1000,
    awayFor: (key) => away[key] ?? 0,
    canRest: (key) => !holding.includes(key),
    idle,
  }).join('');
}

test('tab nhẹ giữ lại tới 12 để đổi tab là có ngay, khuất bao lâu cũng vậy', () => {
  expect(kept('abcdefghijklmn', {}, { away: { c: LINGER * 9 } })).toBe('abcdefghijkl');
});

test('tab có body lớn vừa xem thì giữ, để quay lại không phải dựng lại', () => {
  expect(kept('abcd', { b: 5 * MB, c: 8 * MB })).toBe('abcd');
});

test('tab có body lớn lâu không xem thì gỡ, tab nhẹ sau nó vẫn giữ', () => {
  expect(kept('abcd', { c: 5 * MB }, { away: { c: LINGER } })).toBe('abd');
});

test('nhiều body lớn cùng lúc thì chỉ giữ vừa mức, tính từ cái vừa xem', () => {
  const sizes = { b: 10 * MB, c: 10 * MB, d: 10 * MB };
  expect(kept('abcde', sizes)).toBe('abce');
});

test('tab đang xem và tab vừa xem trước nó luôn được giữ, dù nặng tới đâu', () => {
  const sizes = { a: 90 * MB, b: 90 * MB, c: 2 * MB };
  expect(kept('abc', sizes)).toBe('ab');
});

test('khung nào đang hiện cũng được giữ', () => {
  const sizes = { a: 90 * MB, d: 90 * MB };
  expect(kept('abcd', sizes, { visible: 'ad' })).toBe('abcd');
});

test('tab chưa từng vẽ thì không vẽ sẵn ở chỗ khuất', () => {
  expect(kept('abcd', {}, { mounted: 'c' })).toBe('ac');
});

test('lúc rảnh chỉ bỏ tab nặng đang khuất, tab nhẹ còn nguyên', () => {
  expect(kept('abc', { b: 5 * MB }, { idle: true })).toBe('ac');
});

test('lúc rảnh chỉ còn vài tab request vừa xem, tab loại khác giữ nguyên vì có thứ chỉ nằm trong nó', () => {
  expect(kept('abcdefghij', {}, { idle: true, holding: 'gi' })).toBe('abcdgi');
});
