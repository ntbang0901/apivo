import type { ExampleNode, Spot, TreeNode } from '@/engine/api';
import { type Filter, isFiltering, matcher } from './filter';

export type Nodes = Record<string, TreeNode>;

/** Khóa của nhóm Nháp, cũng là ID của nó trong những gì cây nhớ. */
export const DRAFTS = 'drafts';

/** Một dòng trong cây. */
export interface Row {
  type: 'item' | 'example' | 'empty' | 'drafts' | 'draft';
  key: string;
  /** Phần tử của dòng này, hoặc phần tử chứa nó khi dòng là ví dụ hay lời nhắc. */
  node: TreeNode;
  example: ExampleNode | null;
  depth: number;
  /** `null` khi không mở ra được. */
  open: boolean | null;
  /** Đứng thứ mấy trong những dòng cùng cấp, tính từ 1, và cấp đó có mấy dòng. */
  place: number;
  count: number;
}

export type DropSide = 'before' | 'after' | 'inside';

export const isGroup = ({ kind }: TreeNode) => kind === 'collection' || kind === 'folder';

const draftsNode: TreeNode = {
  id: DRAFTS,
  kind: 'folder',
  name: '',
  parent: null,
  children: [],
  revision: '',
  method: null,
  url: null,
  tags: [],
  status: null,
  color: null,
  examples: [],
  problem: null,
};

export interface Source {
  /** Theo thứ tự đang hiện. */
  roots: string[];
  nodes: Nodes;
  drafts: TreeNode[];
  isOpen: (id: string) => boolean;
  filter: Filter;
  /** Phần tử còn chữ chưa lưu. */
  unsaved: Set<string>;
  starred: Set<string>;
}

/** Các dòng đang thấy, từ trên xuống. Khi lọc, những cấp chứa kết quả tự mở ra. */
export function visibleRows(source: Source): Row[] {
  const { roots, nodes, drafts, isOpen, filter, starred } = source;
  const filtering = isFiltering(filter);
  const match = matcher(source);
  const rows: Row[] = [];

  const push = (row: Omit<Row, 'key' | 'place' | 'count'>, siblings: Row[]) => {
    const { type, node, example } = row;
    const key = {
      item: node.id,
      drafts: DRAFTS,
      draft: `draft/${node.id}`,
      example: `${node.id}/${example?.id}`,
      empty: `${node.id}/`,
    }[type];
    const full = { ...row, key, place: siblings.length + 1, count: 0 };
    rows.push(full);
    siblings.push(full);
    return full;
  };
  const number = (siblings: Row[]) => {
    for (const row of siblings) row.count = siblings.length;
  };

  /** `true` khi có kết quả do chính nó hay thứ bên trong nó làm ra, để cấp trên tự mở. */
  const add = (node: TreeNode, depth: number, above: Above, siblings: Row[]): boolean => {
    const own = match.item(node, above);
    const from = rows.length;
    const canOpen = isGroup(node) || node.examples.length > 0;
    const open = isOpen(node.id);
    const row = push({ type: 'item', node, example: null, depth, open: null }, siblings);
    const inside: Row[] = [];
    let holds = false;
    if (canOpen && (open || filtering)) {
      for (const id of node.children) {
        const child = nodes[id];
        if (child && add(child, depth + 1, own.pass, inside)) holds = true;
      }
      for (const example of node.examples) {
        const found = match.example(example, own);
        if (!found.shown) continue;
        if (found.direct) holds = true;
        push({ type: 'example', node, example, depth: depth + 1, open: null }, inside);
      }
      if (!node.children.length && isGroup(node) && !filtering) {
        push({ type: 'empty', node, example: null, depth: depth + 1, open: null }, inside);
      }
    }
    if (!own.shown && !holds) {
      rows.length = from;
      siblings.pop();
      return false;
    }
    if (canOpen) row.open = open || holds;
    if (!row.open) rows.length = from + 1;
    number(inside);
    return holds || own.direct;
  };

  const top: Row[] = [];
  addDrafts();
  for (const id of roots) {
    const node = nodes[id];
    if (node && (!filter.starred || starred.has(id))) add(node, 0, match.top, top);
  }
  number(top);
  return rows;

  function addDrafts(): void {
    const found = drafts.filter((draft) => match.draft(draft));
    if (!found.length || filter.starred) return;
    const open = filtering || isOpen(DRAFTS);
    const node = { ...draftsNode, children: found.map(({ id }) => id) };
    push({ type: 'drafts', node, example: null, depth: 0, open }, top);
    const inside: Row[] = [];
    if (open) {
      for (const draft of found) {
        const isOpened = draft.examples.length ? isOpen(draft.id) : null;
        push({ type: 'draft', node: draft, example: null, depth: 1, open: isOpened }, inside);
        if (!isOpened) continue;
        const examples: Row[] = [];
        for (const example of draft.examples) {
          push({ type: 'example', node: draft, example, depth: 2, open: null }, examples);
        }
        number(examples);
      }
    }
    number(inside);
  }
}

type Above = ReturnType<typeof matcher>['top'];

function isWithin(id: string | null, container: string, nodes: Nodes): boolean {
  for (let at = id; at; at = nodes[at]?.parent ?? null) if (at === container) return true;
  return false;
}

export interface RootOrder {
  /** Thứ tự thật trong file. */
  roots: string[];
  /** Người dùng đang xem theo thứ tự của mình, nên đổi chỗ được. */
  isManual: boolean;
  starred: Set<string>;
}

/**
 * Chỗ mà các phần tử đang kéo sẽ tới. Trống khi đang kéo nháp, vì nháp chưa có trong cây. Trả về
 * `null` khi không thả được ở đây.
 */
export function dropSpot(
  target: Row,
  side: DropSide,
  moving: string[],
  nodes: Nodes,
  { roots, isManual, starred }: RootOrder,
): Spot | null {
  const { node, type } = target;
  if (type !== 'item' && type !== 'empty') return null;
  if (moving.some((id) => isWithin(node.id, id, nodes))) return null;
  const areRoots = moving.map((id) => nodes[id]?.kind === 'collection');
  if (areRoots.some(Boolean)) {
    if (!areRoots.every(Boolean) || node.kind !== 'collection' || side === 'inside') return null;
    // Bộ có sao luôn đứng trước, nên thả qua ranh giới đó thì nó lại nhảy về chỗ cũ.
    const crosses = moving.some((id) => starred.has(id) !== starred.has(node.id));
    if (!isManual || crosses) return null;
    return { index: roots.indexOf(node.id) + (side === 'after' ? 1 : 0) };
  }
  if (type === 'empty' || side === 'inside') return isGroup(node) ? { parent: node.id } : null;
  if (side === 'after' && isGroup(node) && target.open) return { parent: node.id, index: 0 };
  const siblings = node.parent ? nodes[node.parent]?.children : undefined;
  if (!node.parent || !siblings) return null;
  return { parent: node.parent, index: siblings.indexOf(node.id) + (side === 'after' ? 1 : 0) };
}

/** Chỗ mới khi đẩy các dòng đang chọn lên hoặc xuống một nấc, tính trên những dòng đang thấy. */
export function shiftSpot(
  rows: Row[],
  moving: string[],
  step: 1 | -1,
  nodes: Nodes,
  order: RootOrder,
): Spot | null {
  const edge = nodes[(step < 0 ? moving[0] : moving.at(-1)) ?? ''];
  if (!edge) return null;
  const level = rows.filter(({ type, node }) => type === 'item' && node.parent === edge.parent);
  const next = level[level.findIndex(({ node }) => node.id === edge.id) + step];
  // Coi như đang đóng, vì đi qua một thư mục đang mở là đứng dưới nó chứ không phải chui vào.
  return next && !moving.includes(next.node.id)
    ? dropSpot({ ...next, open: false }, step < 0 ? 'before' : 'after', moving, nodes, order)
    : null;
}
