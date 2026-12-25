import { expect, test } from 'vitest';
import { chooseFloating } from './areas';
import { arrange } from './bars';

const ids = (text: string) => [...text].map((id) => ({ id }));
const order = (items: string, wanted: string) =>
  arrange(ids(items), [...wanted])
    .map(({ id }) => id)
    .join('');

test('xếp theo ý người dùng, mục mới đứng cạnh hàng xóm của nó', () => {
  expect(order('abcd', '')).toBe('abcd');
  expect(order('abcd', 'dcba')).toBe('dcba');
  // `c` chỉ có ở bản app sau: người dùng chưa từng xếp nó.
  expect(order('abcd', 'dba')).toBe('dbca');
  expect(order('xab', 'ba')).toBe('xba');
  // Mục đã bị gỡ khỏi app thì bỏ qua.
  expect(order('ab', 'zba')).toBe('ba');
});

test('cửa sổ hẹp dần thì khung phải nhường chỗ trước, rồi tới thanh bên', () => {
  const sizes = { sidebar: 270, sidePanel: 340 };
  const floats = (width: number, open = true) => {
    const { sidebar, sidePanel } = chooseFloating(width, sizes, open);
    return [sidebar, sidePanel];
  };
  expect(floats(1300)).toEqual([false, false]);
  expect(floats(800)).toEqual([false, true]);
  // Thanh bên đang đóng thì khung phải còn đủ chỗ.
  expect(floats(800, false)).toEqual([false, false]);
  expect(floats(500)).toEqual([true, true]);
});
