import { describe, expect, it } from 'vitest';
import type { Kind, TreeNode } from '@/engine/api';
import { outermost } from '@/state/tree';
import { type Filter, methodOf, NO_FILTER } from './filter';
import { DRAFTS, dropSpot, type Row, type Source, shiftSpot, visibleRows } from './rows';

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
    examples: [{ id: 'ok', name: 'Thành công', status: 201, baseline: false }],
  }),
  node('empty', 'folder', 'orders'),
  node('login', 'request', 'shop', { method: 'GET', url: '{{host}}/login' }),
  node('blog', 'collection', null),
];
const nodes = Object.fromEntries(list.map((one) => [one.id, one]));
const roots = ['shop', 'blog'];
const all = () => true;
const none = () => false;
const rowsOf = (some: Partial<Omit<Source, 'filter'>> & { filter?: Partial<Filter> } = {}) =>
  visibleRows({
    roots,
    nodes,
    drafts: [],
    isOpen: none,
    unsaved: new Set(),
    starred: new Set(),
    ...some,
    filter: { ...NO_FILTER, ...some.filter },
  });
const nameOf = ({ type, example, node }: Row) =>
  ({ example: example?.name, empty: `${node.name} (trống)`, drafts: 'Nháp' })[type as 'empty'] ??
  node.name;
const show = (rows: Row[]) => rows.map((row) => '  '.repeat(row.depth) + nameOf(row));

describe('các dòng của cây', () => {
  it('chỉ hiện phần đang mở', () => {
    expect(show(rowsOf())).toEqual(['shop', 'blog']);
    expect(show(rowsOf({ isOpen: (id) => id === 'shop' }))).toEqual([
      'shop',
      '  Đơn hàng',
      '  login',
      'blog',
    ]);
  });

  it('request có mẫu thì mở ra được, thư mục trống có một dòng nhắc', () => {
    const rows = rowsOf({ roots: ['shop'], isOpen: all });
    expect(show(rows)).toEqual([
      'shop',
      '  Đơn hàng',
      '    create',
      '      Thành công',
      '    empty',
      '      empty (trống)',
      '  login',
    ]);
    expect(rows.find((row) => row.key === 'login')?.open).toBeNull();
  });

  it('mỗi dòng biết mình đứng thứ mấy trong cấp của nó', () => {
    const places = rowsOf({ isOpen: all }).map(({ key, place, count }) => [key, place, count]);
    expect(places).toContainEqual(['orders', 1, 2]);
    expect(places).toContainEqual(['login', 2, 2]);
    expect(places).toContainEqual(['blog', 2, 2]);
    expect(places).toContainEqual(['create/ok', 1, 1]);
  });
});

describe('nhóm Nháp', () => {
  const drafts = [node('d1', 'request', null, { name: '/books', method: 'POST' })];

  it('đứng đầu cây, đóng mở được, và biến mất khi không còn nháp', () => {
    expect(show(rowsOf({ drafts, isOpen: (id) => id === DRAFTS }))).toEqual([
      'Nháp',
      '  /books',
      'shop',
      'blog',
    ]);
    expect(show(rowsOf({ drafts }))).toEqual(['Nháp', 'shop', 'blog']);
    expect(show(rowsOf())).toEqual(['shop', 'blog']);
  });

  it('nháp có ví dụ cũng mở ra được', () => {
    const [draft] = drafts;
    const examples = [{ id: 'v', name: 'Còn hàng', status: 200, baseline: true }];
    const list = draft ? [{ ...draft, examples }] : [];
    const rows = rowsOf({ drafts: list, isOpen: (id) => id === DRAFTS || id === 'd1' });
    expect(show(rows).slice(0, 3)).toEqual(['Nháp', '  /books', '    Còn hàng']);
  });

  it('lọc cả nháp', () => {
    expect(show(rowsOf({ drafts, filter: { query: 'books' } }))).toEqual(['Nháp', '  /books']);
    expect(show(rowsOf({ drafts, filter: { methods: ['GET'] } }))).not.toContain('Nháp');
  });
});

describe('lọc', () => {
  const found = (filter: Partial<Filter>, some: Partial<Omit<Source, 'filter'>> = {}) =>
    show(rowsOf({ ...some, filter }));

  it('không cần gõ dấu, và tự mở các cấp chứa kết quả', () => {
    expect(found({ query: 'thanh cong' })).toEqual([
      'shop',
      '  Đơn hàng',
      '    create',
      '      Thành công',
    ]);
    expect(found({ query: 'LOGIN' })).toEqual(['shop', '  login']);
  });

  it('gõ được method, địa chỉ, nhãn và cả tên thư mục cùng lúc', () => {
    const create = ['shop', '  Đơn hàng', '    create'];
    expect(found({ query: 'post nhanh' })).toEqual(create);
    expect(found({ query: 'đơn hàng post' })).toEqual(create);
  });

  it('thư mục khớp thì vẫn mở ra xem bên trong được', () => {
    expect(found({ query: 'don hang' })).toContain('  Đơn hàng');
    expect(found({ query: 'empty' }, { isOpen: (id) => id === 'empty' })).toEqual([
      'shop',
      '  Đơn hàng',
      '    empty',
    ]);
    expect(found({ query: 'đơn hàng' }, { isOpen: (id) => id === 'orders' })).toEqual([
      'shop',
      '  Đơn hàng',
      '    create',
      '    empty',
    ]);
  });

  it('chọn method thì chỉ còn request dùng method đó', () => {
    expect(found({ methods: ['GET'] })).toEqual(['shop', '  login']);
    expect(found({ methods: ['GET'], query: 'create' })).toEqual([]);
  });

  it('loại không có method thì lọc theo nhãn của loại', () => {
    const socket = node('gia', 'websocket', 'shop', { url: 'wss://a.test' });
    const shop = { ...(nodes.shop as TreeNode), children: ['orders', 'login', 'gia'] };
    const more = { nodes: { ...nodes, shop, gia: socket } };
    expect(found({ methods: ['WS'] }, more)).toEqual(['shop', '  gia']);
    expect(found({ query: 'ws' }, more)).toEqual(['shop', '  gia']);
    expect(methodOf(shop)).toBeNull();
  });

  it('nhãn của thư mục có hiệu lực với mọi thứ bên trong', () => {
    const tagged = { ...nodes, orders: { ...(nodes.orders as TreeNode), tags: ['bán'] } };
    expect(found({ tags: ['bán'] }, { nodes: tagged })).toEqual(['shop', '  Đơn hàng']);
    expect(found({ tags: ['bán'], methods: ['POST'] }, { nodes: tagged })).toEqual([
      'shop',
      '  Đơn hàng',
      '    create',
    ]);
  });

  it('chỉ xem phần tử chưa lưu, hoặc collection có sao', () => {
    expect(found({ unsaved: true }, { unsaved: new Set(['login']) })).toEqual(['shop', '  login']);
    expect(found({ starred: true }, { starred: new Set(['blog']) })).toEqual(['blog']);
  });
});

describe('chỗ thả khi kéo', () => {
  const row = (id: string, open: boolean | null = false): Row => ({
    type: 'item',
    key: id,
    node: nodes[id] as TreeNode,
    example: null,
    depth: 0,
    open,
    place: 1,
    count: 1,
  });
  const order = { roots, isManual: true, starred: new Set<string>() };
  const spot = (id: string, side: 'before' | 'after' | 'inside', moving: string[], open = false) =>
    dropSpot(row(id, open), side, moving, nodes, order);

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

  it('collection không đổi chỗ được khi đang xem theo thứ tự khác, hay qua ranh giới có sao', () => {
    const at = (some: Partial<typeof order>) =>
      dropSpot(row('blog'), 'after', ['shop'], nodes, { ...order, ...some });
    expect(at({ isManual: false })).toBeNull();
    expect(at({ starred: new Set(['shop']) })).toBeNull();
    expect(at({ starred: new Set(['shop', 'blog']) })).toEqual({ index: 2 });
  });

  it('nháp thả được vào mọi chỗ trong cây, trừ cấp ngoài cùng', () => {
    expect(spot('orders', 'inside', [])).toEqual({ parent: 'orders' });
    expect(spot('login', 'before', [])).toEqual({ parent: 'shop', index: 1 });
    expect(spot('blog', 'after', [])).toBeNull();
  });

  it('không thả được vào chính nó hay vào bên trong nó', () => {
    expect(spot('orders', 'inside', ['orders'])).toBeNull();
    expect(spot('create', 'before', ['orders'])).toBeNull();
  });

  it('request không chứa được gì', () => {
    expect(spot('login', 'inside', ['create'])).toBeNull();
  });
});

describe('đẩy lên xuống bằng phím', () => {
  const order = { roots, isManual: true, starred: new Set<string>() };
  const rows = rowsOf({ isOpen: all });
  it('đi qua cả một thư mục đang mở, và dừng ở đầu với cuối', () => {
    expect(shiftSpot(rows, ['login'], -1, nodes, order)).toEqual({ parent: 'shop', index: 0 });
    expect(shiftSpot(rows, ['orders'], 1, nodes, order)).toEqual({ parent: 'shop', index: 2 });
    expect(shiftSpot(rows, ['login'], 1, nodes, order)).toBeNull();
    expect(shiftSpot(rows, ['blog'], -1, nodes, order)).toEqual({ index: 0 });
  });
});

it('chọn cả thư mục lẫn thứ bên trong thì chỉ tính thư mục', () => {
  expect(outermost(['create', 'orders', 'login'], nodes)).toEqual(['orders', 'login']);
});
