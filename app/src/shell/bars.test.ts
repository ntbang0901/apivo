import { renderHook } from '@testing-library/react';
import { expect, test } from 'vitest';
import { fillMemory } from '@/state/memory';
import type { MenuAction } from '@/ui/Menu';
import { arrange, barMenu, useBar } from './bars';
import { contributions, register } from './registry';

const ids = (text: string) => [...text].map((id) => ({ id }));
const order = (items: string, wanted: string) =>
  arrange(ids(items), [...wanted])
    .map(({ id }) => id)
    .join('');

test('arranged as the user likes, new entries stand beside their neighbours', () => {
  expect(order('abcd', '')).toBe('abcd');
  expect(order('abcd', 'dcba')).toBe('dcba');
  // `c` only exists in a later app version: the user never arranged it.
  expect(order('abcd', 'dba')).toBe('dbca');
  expect(order('xab', 'ba')).toBe('xba');
  // Entries removed from the app are skipped.
  expect(order('ab', 'zba')).toBe('ba');
});

test('moving shows on the bar, and is not offered when there is no room', () => {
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
  expect(menuOf('một')('Move earlier')?.disabled).toBe(true);
  expect(menuOf('hai')('Move later')?.disabled).toBe(true);
  menuOf('một')('Move later')?.onSelect();
  expect(left()).toEqual(['hai', 'một']);
  menuOf('một')('Move earlier')?.onSelect();
  expect(left()).toEqual(['một', 'hai']);
  expect(menuOf('phải')('Move earlier')?.disabled).toBe(true);
});
