import { expect, test } from 'vitest';
import type { KnownWorkspace } from '@/engine/api';
import { known } from '../../../tests/workspaces';
import { arrange, pick, type TableView } from './table';

const view = (change: Partial<TableView> = {}): TableView => ({
  shown: 'all',
  by: 'openedAt',
  down: true,
  ...change,
});
const ids = (list: KnownWorkspace[]) => list.map(({ id }) => id);

const list = [
  known('Đơn hàng', { openedAt: 3, branch: 'main' }),
  known('Ảnh', { openedAt: 9 }),
  known('Cũ', { archivedAt: 5, branch: 'main' }),
  known('dự án 10', { openedAt: 5, branch: 'a/b' }),
  known('dự án 9', { openedAt: 4 }),
];

test('each section has exactly its own workspaces', () => {
  expect(ids(pick(list, 'all'))).toEqual(['Đơn hàng', 'Ảnh', 'dự án 10', 'dự án 9']);
  expect(ids(pick(list, 'git'))).toEqual(['Đơn hàng', 'dự án 10']);
  expect(ids(pick(list, 'archived'))).toEqual(['Cũ']);
});

test('sorts names in Vietnamese order, numbers by value', () => {
  const order = ids(arrange(list, view({ by: 'name', down: false }), '', {}));
  expect(order).toEqual(['Ảnh', 'dự án 9', 'dự án 10', 'Đơn hàng']);
});

test('unknown sizes go last in either direction', () => {
  const sized = (size: number) => ({
    collections: 0,
    environments: 0,
    requests: 0,
    changes: null,
    size,
  });
  const details = { Ảnh: sized(10), 'dự án 9': sized(900), 'dự án 10': null };
  const first = (down: boolean) =>
    ids(arrange(list, view({ by: 'size', down }), '', details)).slice(0, 2);
  expect(first(true)).toEqual(['dự án 9', 'Ảnh']);
  expect(first(false)).toEqual(['Ảnh', 'dự án 9']);
});

test('typing without accents still finds, folders too', () => {
  expect(ids(arrange(list, view(), 'don hang', {}))).toEqual(['Đơn hàng']);
  expect(ids(arrange(list, view(), '/du-an/dự', {}))).toEqual(['dự án 10', 'dự án 9']);
});
