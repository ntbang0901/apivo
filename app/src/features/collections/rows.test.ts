import { describe, expect, it } from 'vitest';
import type { Kind, TreeNode } from '@/engine/api';
import { dropSpot, type Row, visibleRows } from './rows';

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

const list = [
  node('shop', 'collection', null, { children: ['orders', 'login'] }),
  node('orders', 'folder', 'shop', { children: ['create', 'empty'], name: 'Đơn hàng' }),
  node('create', 'request', 'orders', {
    method: 'POST',
    url: '/don-hang',
    tags: ['nhanh'],
    examples: [{ id: 'ok', name: 'Thành công', status: 201 }],
  }),
  node('empty', 'folder', 'orders'),
  node('login', 'request', 'shop', { method: 'GET', url: '{{host}}/login' }),
  node('blog', 'collection', null),
];
const nodes = Object.fromEntries(list.map((one) => [one.id, one]));
const roots = ['shop', 'blog'];
const all = () => true;
const show = (rows: Row[]) =>
  rows.map(
    (row) =>
      `${'  '.repeat(row.depth)}${row.example?.name ?? row.node.name}${row.empty ? ' (trống)' : ''}`,
  );

describe('các dòng của cây', () => {
  it('chỉ hiện phần đang mở', () => {
    expect(show(visibleRows(roots, nodes, () => false, ''))).toEqual(['shop', 'blog']);
    expect(show(visibleRows(roots, nodes, (id) => id === 'shop', ''))).toEqual([
      'shop',
      '  Đơn hàng',
      '  login',
      'blog',
    ]);
  });

  it('request có mẫu thì mở ra được, thư mục trống có một dòng nhắc', () => {
    expect(show(visibleRows(['shop'], nodes, all, ''))).toEqual([
      'shop',
      '  Đơn hàng',
      '    create',
      '      Thành công',
      '    empty',
      '      empty (trống)',
      '  login',
    ]);
    const rows = visibleRows(['shop'], nodes, all, '');
    expect(rows.find((row) => row.node.id === 'login')?.open).toBeNull();
  });

  it('lọc không cần gõ dấu, và tự mở các cấp chứa kết quả', () => {
    expect(show(visibleRows(roots, nodes, () => false, 'thanh cong'))).toEqual([
      'shop',
      '  Đơn hàng',
      '    create',
      '      Thành công',
    ]);
    expect(show(visibleRows(roots, nodes, () => false, 'LOGIN'))).toEqual(['shop', '  login']);
  });

  it('lọc được theo method, địa chỉ và nhãn cùng lúc', () => {
    expect(show(visibleRows(roots, nodes, () => false, 'post nhanh'))).toEqual([
      'shop',
      '  Đơn hàng',
      '    create',
    ]);
  });

  it('thư mục khớp thì vẫn mở ra xem bên trong được', () => {
    expect(show(visibleRows(roots, nodes, () => false, 'don hang'))).toContain('  Đơn hàng');
    expect(show(visibleRows(roots, nodes, (id) => id === 'empty', 'empty'))).toEqual([
      'shop',
      '  Đơn hàng',
      '    empty',
    ]);
    const open = visibleRows(roots, nodes, (id) => id === 'orders', 'đơn hàng');
    expect(show(open)).toEqual(['shop', '  Đơn hàng', '    create', '    empty']);
  });
});

describe('chỗ thả khi kéo', () => {
  const row = (id: string, open: boolean | null = false): Row => ({
    key: id,
    node: nodes[id] as TreeNode,
    example: null,
    empty: false,
    depth: 0,
    open,
  });
  const spot = (id: string, side: 'before' | 'after' | 'inside', moving: string[], open = false) =>
    dropSpot(row(id, open), side, moving, nodes, roots);

  it('trước hoặc sau một dòng, tính trên danh sách đang thấy', () => {
    expect(spot('orders', 'before', ['login'])).toEqual({ parent: 'shop', index: 0 });
    expect(spot('login', 'after', ['create'])).toEqual({ parent: 'shop', index: 2 });
  });

  it('thả vào trong thì nằm cuối, thả ngay dưới thư mục đang mở thì nằm đầu', () => {
    expect(spot('blog', 'inside', ['login'])).toEqual({ parent: 'blog' });
    expect(spot('orders', 'after', ['login'], true)).toEqual({ parent: 'orders', index: 0 });
  });

  it('collection chỉ đổi chỗ với collection', () => {
    expect(spot('blog', 'after', ['shop'])).toEqual({ index: 2 });
    expect(spot('orders', 'inside', ['blog'])).toBeNull();
    expect(spot('blog', 'before', ['login'])).toBeNull();
  });

  it('không thả được vào chính nó hay vào bên trong nó', () => {
    expect(spot('orders', 'inside', ['orders'])).toBeNull();
    expect(spot('create', 'before', ['orders'])).toBeNull();
  });

  it('request không chứa được gì', () => {
    expect(spot('login', 'inside', ['create'])).toBeNull();
  });
});
