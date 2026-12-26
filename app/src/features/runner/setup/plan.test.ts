import { describe, expect, it } from 'vitest';
import { blankCollection, blankFolder, blankRequest } from '@/state/blank';
import { useTree } from '@/state/tree';
import { socket } from '../../../../tests/kinds';
import { fillWorld } from '../../../../tests/world';
import { blankConfig } from '../config';
import { candidatesIn, inOrder, linesOf, moved, passedOver, planOf } from './plan';

const request = (id: string, parent: string, tags: string[] = []) => ({
  id,
  parent,
  doc: { kind: 'request' as const, ...blankRequest({ name: id, tags }) },
});

function shop() {
  fillWorld([
    { id: 'kho', doc: { kind: 'collection', ...blankCollection('Kho 📦') } },
    { id: 'nhập', parent: 'kho', doc: { kind: 'folder', ...blankFolder('Nhập'), tags: ['nhanh'] } },
    request('a', 'nhập'),
    request('b', 'nhập', ['ghi']),
    request('c', 'kho'),
    { id: 'đơn', doc: { kind: 'collection', ...blankCollection('Đơn') } },
    request('d', 'đơn', ['nhanh']),
  ]);
  return useTree.getState().nodes;
}

const ids = (list: { node: { id: string } }[]) => list.map(({ node }) => node.id);

describe('mục không chạy được cả bộ', () => {
  it('được đếm theo loại, bỏ qua những mục đã bỏ chọn hoặc bị lọc theo nhãn', () => {
    const chat = (id: string, tags: string[] = []) => ({
      id,
      parent: 'kho',
      doc: socket({ name: id, tags }),
    });
    fillWorld([
      { id: 'kho', doc: { kind: 'collection', ...blankCollection('Kho') } },
      request('a', 'kho'),
      chat('x'),
      chat('y', ['bỏ']),
      chat('z'),
    ]);
    const { nodes } = useTree.getState();
    expect(ids(candidatesIn(['kho'], nodes))).toEqual(['a']);
    const config = blankConfig({ skip: ['z'], skipTags: ['bỏ'] });
    expect(passedOver(['kho'], nodes, config)).toEqual([['websocket', 1]]);
    expect(passedOver(['a'], nodes, config)).toEqual([]);
  });
});

describe('chọn request sẽ chạy', () => {
  it('lấy request trong những phần tử được chọn, mỗi request một lần', () => {
    const nodes = shop();
    expect(ids(candidatesIn(['kho'], nodes))).toEqual(['a', 'b', 'c']);
    expect(ids(candidatesIn(['c', 'nhập', 'a'], nodes))).toEqual(['a', 'b', 'c']);
    expect(ids(candidatesIn(['đơn', 'c'], nodes))).toEqual(['d', 'c']);
    expect(candidatesIn(['đã xóa'], nodes)).toEqual([]);
  });

  it('nhãn của folder tính cho mọi request bên trong', () => {
    const all = candidatesIn(['kho', 'đơn'], shop());
    const picked = (change: object) => ids(planOf(all, blankConfig(change)));
    expect(picked({ tags: ['nhanh'] })).toEqual(['a', 'b', 'd']);
    expect(picked({ tags: ['nhanh'], skipTags: ['ghi'] })).toEqual(['a', 'd']);
    expect(picked({ skipTags: ['nhanh'] })).toEqual(['c']);
  });

  it('đổi thứ tự không trộn hai collection vào nhau', () => {
    const all = candidatesIn(['kho', 'đơn'], shop());
    expect(ids(planOf(all, blankConfig({ order: ['d', 'c', 'a'] })))).toEqual(['c', 'a', 'b', 'd']);
  });

  it('mỗi đoạn cùng folder có một dòng tên', () => {
    const nodes = shop();
    const plan = planOf(candidatesIn(['kho'], nodes), blankConfig({ order: ['a', 'c', 'b'] }));
    const lines = linesOf(plan, nodes).map((line) =>
      line.type === 'group' ? `${line.names.join('/')}: ${line.ids}` : line.key,
    );
    expect(lines).toEqual(['Nhập: a', 'a', 'c', 'Nhập: b', 'b']);
  });
});

/** Cùng các ca với `a_new_request_follows_its_neighbour` ở phần ruột. */
it.each([
  ['abc', '', 'abc'],
  ['abc', 'cab', 'cab'],
  ['axb', 'ba', 'bax'],
  ['xab', 'ba', 'xba'],
  ['axyb', 'ba', 'baxy'],
  ['a', '-a', 'a'],
])('cây %s, thứ tự đã xếp %s thì chạy %s', (tree, order, expected) => {
  expect(inOrder([...tree], [...order], (id) => id).join('')).toBe(expected);
});

it.each([
  ['abcd', 'c', 'a', 'cabd'],
  ['abcd', 'ac', null, 'bdac'],
  ['abcd', 'a', 'a', 'abcd'],
  ['abcd', 'ad', 'c', 'badc'],
])('%s: đưa %s tới trước %s', (all, ids, before, expected) => {
  expect(moved([...all], [...ids], before).join('')).toBe(expected);
});
