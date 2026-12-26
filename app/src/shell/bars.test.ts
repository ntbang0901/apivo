import { renderHook } from '@testing-library/react';
import { expect, test } from 'vitest';
import { fillMemory } from '@/state/memory';
import type { MenuAction } from '@/ui/Menu';
import { chooseFloating } from './areas';
import { arrange, barMenu, useBar } from './bars';
import { contributions, register } from './registry';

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

test('đổi chỗ thì trên thanh phải thấy đổi, hết chỗ thì không bấm được', () => {
  const item = (id: string, side: 'left' | 'right', order: number) => ({
    id,
    side,
    order,
    title: () => id,
    component: () => null,
  });
  register({
    id: 'thử',
    status: [
      item('một', 'left', 1),
      item('phải', 'right', 2),
      item('ẩn', 'left', 3),
      item('hai', 'left', 4),
    ],
  });
  fillMemory({ app: { 'bar status': { hidden: ['ẩn'], order: [] } }, workspace: {} });
  const menuOf = (id: string) => {
    const target = document.createElement('div');
    target.dataset.barItem = id;
    const entries = barMenu('status', target) as MenuAction[];
    return (label: string) => entries.find((entry) => entry.label === label);
  };
  const left = () => {
    const items = renderHook(() => useBar('status', contributions('status'))).result.current;
    return items.filter(({ side }) => side === 'left').map(({ id }) => id);
  };
  expect(left()).toEqual(['một', 'hai']);
  expect(menuOf('một')('Đưa lên trước')?.disabled).toBe(true);
  expect(menuOf('hai')('Đưa ra sau')?.disabled).toBe(true);
  menuOf('một')('Đưa ra sau')?.onSelect();
  expect(left()).toEqual(['hai', 'một']);
  menuOf('một')('Đưa lên trước')?.onSelect();
  expect(left()).toEqual(['một', 'hai']);
  expect(menuOf('phải')('Đưa lên trước')?.disabled).toBe(true);
});
