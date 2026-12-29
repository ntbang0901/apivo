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

test('searches for a place to save at every level, skipping requests', () => {
  expect(findPlaces('order', ['shop'], nodes).map(({ id }) => id)).toEqual([
    'orders',
    'old orders',
  ]);
});

test('nothing can be put into a folder that failed to read, nor inside it', () => {
  const broken = { ...nodes, orders: { ...nodes.orders, problem: 'hỏng' } as unknown as TreeNode };
  expect(findPlaces('order', ['shop'], broken)).toEqual([]);
});

test('the path to a folder from the collection', () => {
  expect(pathTo('old orders', nodes).map(({ id }) => id)).toEqual(['shop', 'orders', 'old orders']);
  expect(pathTo(null, nodes)).toEqual([]);
  expect(pathTo('đã xóa', nodes)).toEqual([]);
});
