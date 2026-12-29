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

describe('the tree rows', () => {
  it('shows only what is expanded', () => {
    expect(show(rowsOf())).toEqual(['shop', 'blog']);
    expect(show(rowsOf({ isOpen: (id) => id === 'shop' }))).toEqual([
      'shop',
      '  Đơn hàng',
      '  login',
      'blog',
    ]);
  });

  it('a request with examples can expand, an empty folder has a hint row', () => {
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

  it('each row knows its position within its level', () => {
    const places = rowsOf({ isOpen: all }).map(({ key, place, count }) => [key, place, count]);
    expect(places).toContainEqual(['orders', 1, 2]);
    expect(places).toContainEqual(['login', 2, 2]);
    expect(places).toContainEqual(['blog', 2, 2]);
    expect(places).toContainEqual(['create/ok', 1, 1]);
  });
});

describe('the Drafts group', () => {
  const drafts = [node('d1', 'request', null, { name: '/books', method: 'POST' })];

  it('sits at the top, opens and closes, and vanishes when there are no drafts', () => {
    expect(show(rowsOf({ drafts, isOpen: (id) => id === DRAFTS }))).toEqual([
      'Nháp',
      '  /books',
      'shop',
      'blog',
    ]);
    expect(show(rowsOf({ drafts }))).toEqual(['Nháp', 'shop', 'blog']);
    expect(show(rowsOf())).toEqual(['shop', 'blog']);
  });

  it('a draft with examples can expand too', () => {
    const [draft] = drafts;
    const examples = [{ id: 'v', name: 'Còn hàng', status: 200, baseline: true }];
    const list = draft ? [{ ...draft, examples }] : [];
    const rows = rowsOf({ drafts: list, isOpen: (id) => id === DRAFTS || id === 'd1' });
    expect(show(rows).slice(0, 3)).toEqual(['Nháp', '  /books', '    Còn hàng']);
  });

  it('filters drafts too', () => {
    expect(show(rowsOf({ drafts, filter: { query: 'books' } }))).toEqual(['Nháp', '  /books']);
    expect(show(rowsOf({ drafts, filter: { methods: ['GET'] } }))).not.toContain('Nháp');
  });
});

describe('filtering', () => {
  const found = (filter: Partial<Filter>, some: Partial<Omit<Source, 'filter'>> = {}) =>
    show(rowsOf({ ...some, filter }));

  it('needs no accents typed, and expands the levels holding results', () => {
    expect(found({ query: 'thanh cong' })).toEqual([
      'shop',
      '  Đơn hàng',
      '    create',
      '      Thành công',
    ]);
    expect(found({ query: 'LOGIN' })).toEqual(['shop', '  login']);
  });

  it('method, address, label and folder names can be typed together', () => {
    const create = ['shop', '  Đơn hàng', '    create'];
    expect(found({ query: 'post nhanh' })).toEqual(create);
    expect(found({ query: 'đơn hàng post' })).toEqual(create);
  });

  it('a matching folder can still be expanded to look inside', () => {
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

  it('picking a method leaves only requests using it', () => {
    expect(found({ methods: ['GET'] })).toEqual(['shop', '  login']);
    expect(found({ methods: ['GET'], query: 'create' })).toEqual([]);
  });

  it("kinds without a method filter by the kind's label", () => {
    const socket = node('gia', 'websocket', 'shop', { url: 'wss://a.test' });
    const shop = { ...(nodes.shop as TreeNode), children: ['orders', 'login', 'gia'] };
    const more = { nodes: { ...nodes, shop, gia: socket } };
    expect(found({ methods: ['WS'] }, more)).toEqual(['shop', '  gia']);
    expect(found({ query: 'ws' }, more)).toEqual(['shop', '  gia']);
    expect(methodOf(shop)).toBeNull();
  });

  it("a folder's label applies to everything inside", () => {
    const tagged = { ...nodes, orders: { ...(nodes.orders as TreeNode), tags: ['bán'] } };
    expect(found({ tags: ['bán'] }, { nodes: tagged })).toEqual(['shop', '  Đơn hàng']);
    expect(found({ tags: ['bán'], methods: ['POST'] }, { nodes: tagged })).toEqual([
      'shop',
      '  Đơn hàng',
      '    create',
    ]);
  });

  it('shows only unsaved items, or starred collections', () => {
    expect(found({ unsaved: true }, { unsaved: new Set(['login']) })).toEqual(['shop', '  login']);
    expect(found({ starred: true }, { starred: new Set(['blog']) })).toEqual(['blog']);
  });
});

describe('drop positions while dragging', () => {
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

  it('before or after a row, computed on the visible list', () => {
    expect(spot('orders', 'before', ['login'])).toEqual({ parent: 'shop', index: 0 });
    expect(spot('login', 'after', ['create'])).toEqual({ parent: 'shop', index: 2 });
  });

  it('dropped inside goes last, dropped right under an open folder goes first', () => {
    expect(spot('blog', 'inside', ['login'])).toEqual({ parent: 'blog' });
    expect(spot('orders', 'after', ['login'], true)).toEqual({ parent: 'orders', index: 0 });
  });

  it('a collection only swaps with collections', () => {
    expect(spot('blog', 'after', ['shop'])).toEqual({ index: 2 });
    expect(spot('orders', 'inside', ['blog'])).toBeNull();
    expect(spot('blog', 'before', ['login'])).toBeNull();
  });

  it('collections cannot be reordered while viewed in another order, or across the starred boundary', () => {
    const at = (some: Partial<typeof order>) =>
      dropSpot(row('blog'), 'after', ['shop'], nodes, { ...order, ...some });
    expect(at({ isManual: false })).toBeNull();
    expect(at({ starred: new Set(['shop']) })).toBeNull();
    expect(at({ starred: new Set(['shop', 'blog']) })).toEqual({ index: 2 });
  });

  it('drafts can be dropped anywhere in the tree except the top level', () => {
    expect(spot('orders', 'inside', [])).toEqual({ parent: 'orders' });
    expect(spot('login', 'before', [])).toEqual({ parent: 'shop', index: 1 });
    expect(spot('blog', 'after', [])).toBeNull();
  });

  it('nothing can be dropped into itself or inside itself', () => {
    expect(spot('orders', 'inside', ['orders'])).toBeNull();
    expect(spot('create', 'before', ['orders'])).toBeNull();
  });

  it('a request cannot hold anything', () => {
    expect(spot('login', 'inside', ['create'])).toBeNull();
  });
});

describe('moving up and down by keyboard', () => {
  const order = { roots, isManual: true, starred: new Set<string>() };
  const rows = rowsOf({ isOpen: all });
  it('steps over a whole open folder, and stops at the ends', () => {
    expect(shiftSpot(rows, ['login'], -1, nodes, order)).toEqual({ parent: 'shop', index: 0 });
    expect(shiftSpot(rows, ['orders'], 1, nodes, order)).toEqual({ parent: 'shop', index: 2 });
    expect(shiftSpot(rows, ['login'], 1, nodes, order)).toBeNull();
    expect(shiftSpot(rows, ['blog'], -1, nodes, order)).toEqual({ index: 0 });
  });
});

it('selecting a folder and things inside it counts only the folder', () => {
  expect(outermost(['create', 'orders', 'login'], nodes)).toEqual(['orders', 'login']);
});
