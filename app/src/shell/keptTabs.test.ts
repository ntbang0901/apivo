import { expect, test } from 'vitest';
import { keptTabs } from './keptTabs';

const MB = 1024 * 1024;

/** `recent` đứng đầu là tab đang xem. Tab nào không ghi cỡ thì nhẹ. */
function kept(
  recent: string,
  sizes: Record<string, number> = {},
  { mounted = recent, visible = recent[0] ?? '', idle = false } = {},
): string {
  return keptTabs({
    recent: [...recent],
    mounted: new Set(mounted),
    visible: new Set(visible),
    weigh: (key) => sizes[key] ?? 1000,
    idle,
  }).join('');
}

test('tab nhẹ giữ lại tới 12 để đổi tab là có ngay', () => {
  expect(kept('abcdefghijklmn')).toBe('abcdefghijkl');
});

test('tab có body lớn lâu không xem thì gỡ, tab nhẹ sau nó vẫn giữ', () => {
  const sizes = { c: 5 * MB, d: 5 * MB, e: 30 * MB };
  expect(kept('abcdef', sizes)).toBe('abcf');
});

test('tab đang xem và tab vừa xem trước nó luôn được giữ, dù nặng tới đâu', () => {
  const sizes = { a: 30 * MB, b: 30 * MB, c: 2 * MB };
  expect(kept('abc', sizes)).toBe('ab');
});

test('khung nào đang hiện cũng được giữ', () => {
  const sizes = { a: 30 * MB, d: 30 * MB };
  expect(kept('abcd', sizes, { visible: 'ad' })).toBe('abcd');
});

test('tab chưa từng vẽ thì không vẽ sẵn ở chỗ khuất', () => {
  expect(kept('abcd', {}, { mounted: 'c' })).toBe('ac');
});

test('lúc rảnh chỉ bỏ tab nặng đang khuất, tab nhẹ còn nguyên', () => {
  const sizes = { b: 5 * MB };
  expect(kept('abc', sizes, { idle: true })).toBe('ac');
});
