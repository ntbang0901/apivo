import { beforeEach, expect, test } from 'vitest';
import type { Kind, TreeNode } from '@/engine/api';
import { fillTree } from '@/state/tree';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { sortChildren } from './actions';
import { canPasteLinked, copyItems } from './clipboard';

const node = (id: string, kind: Kind, parent: string | null, some: Partial<TreeNode> = {}) =>
  ({
    id,
    kind,
    parent,
    name: id,
    children: [],
    revision: '',
    method: null,
    url: null,
    tags: [],
    status: null,
    color: null,
    examples: [],
    problem: null,
    ...some,
  }) satisfies TreeNode;

beforeEach(() => {
  fillWorld();
  const list = [
    node('shop', 'collection', null, { children: ['gia', 'nhom', 'xoa', 'xem'] }),
    node('gia', 'websocket', 'shop'),
    node('nhom', 'folder', 'shop'),
    node('xoa', 'request', 'shop', { method: 'DELETE' }),
    node('xem', 'request', 'shop', { method: 'GET' }),
  ];
  const nodes = Object.fromEntries(list.map((one) => [one.id, one]));
  fillTree({ collections: ['shop'], environments: [], mocks: [], nodes });
});

test('sorted by method, WebSockets come after requests', async () => {
  const engine = fakeEngine();
  await sortChildren('shop', 'method');
  expect(engine.paramsOf('item.move')[0]?.ids).toEqual(['nhom', 'xem', 'xoa', 'gia']);
});

test('only requests and the groups holding them can be pasted as links', () => {
  copyItems(['gia']);
  expect(canPasteLinked('shop')).toBe(false);
  copyItems(['gia', 'xem']);
  expect(canPasteLinked('shop')).toBe(true);
  copyItems(['nhom']);
  expect(canPasteLinked('shop')).toBe(true);
});
