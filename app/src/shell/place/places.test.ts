import { expect, test } from 'vitest';
import type { TreeNode } from '@/engine/api';
import { findPlaces, pathTo } from './places';

const node = (id: string, kind: string, parent: string | null, children: string[] = []) =>
  ({ id, kind, parent, children, name: id, problem: null }) as unknown as TreeNode;

const nodes = {
  shop: node('shop', 'collection', null, ['orders', 'books']),
  orders: node('orders', 'folder', 'shop', ['old orders', 'new order']),
  'old orders': node('old orders', 'folder', 'orders'),
  'new order': node('new order', 'request', 'orders'),
  books: node('books', 'folder', 'shop'),
};

test('tìm nơi lưu ở mọi cấp, bỏ qua request', () => {
  expect(findPlaces('order', ['shop'], nodes).map(({ id }) => id)).toEqual([
    'orders',
    'old orders',
  ]);
});

test('folder đọc hỏng thì không đặt gì vào được, kể cả trong lòng nó', () => {
  const broken = { ...nodes, orders: { ...nodes.orders, problem: 'hỏng' } as unknown as TreeNode };
  expect(findPlaces('order', ['shop'], broken)).toEqual([]);
});

test('đường tới một folder kể từ collection', () => {
  expect(pathTo('old orders', nodes).map(({ id }) => id)).toEqual(['shop', 'orders', 'old orders']);
  expect(pathTo(null, nodes)).toEqual([]);
  expect(pathTo('đã xóa', nodes)).toEqual([]);
});
