import type { ExampleNode, Spot, TreeNode } from '@/engine/api';
import { isGroup } from '@/state/tree';
import { type Filter, isFiltering, matcher } from './filter';

export type Nodes = Record<string, TreeNode>;

/** Key of the Drafts group, also its ID in what the tree remembers. */
export const DRAFTS = 'drafts';

/** One row of the tree. */
export interface Row {
  type: 'item' | 'example' | 'empty' | 'drafts' | 'draft';
  key: string;
  /** The item of this row, or the item holding it when the row is an example or a hint. */
  node: TreeNode;
  example: ExampleNode | null;
  depth: number;
  /** `null` when it cannot expand. */
  open: boolean | null;
  /** Position among rows of the same level, counted from 1, and how many rows that level has. */
  place: number;
  count: number;
}

export type DropSide = 'before' | 'after' | 'inside';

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
  /** In the order shown. */
  roots: string[];
  nodes: Nodes;
  drafts: TreeNode[];
  isOpen: (id: string) => boolean;
  filter: Filter;
  /** The item has unsaved changes. */
  unsaved: Set<string>;
  starred: Set<string>;
}

/** The visible rows, top to bottom. While filtering, levels holding results expand on their own. */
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

  /** `true` when it or something inside produced a result, so parents expand. */
  const add = (node: TreeNode, depth: number, above: Above, siblings: Row[]): boolean => {
    const own = match.item(node, above);
    const from = rows.length;
    const canOpen = isGroup(node.kind) || node.examples.length > 0;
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
      if (!node.children.length && isGroup(node.kind) && !filtering) {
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
  /** The real order in the file. */
  roots: string[];
  /** The user is viewing in the file's own order, so rows can be reordered. */
  isManual: boolean;
  starred: Set<string>;
}

/**
 * Where the dragged items will go. Empty while dragging drafts, which are not in the tree yet. Returns `null`
 * when they cannot be dropped here.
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
    // The starred group is always first, so dropping across the boundary would jump straight back.
    const crosses = moving.some((id) => starred.has(id) !== starred.has(node.id));
    if (!isManual || crosses) return null;
    return { index: roots.indexOf(node.id) + (side === 'after' ? 1 : 0) };
  }
  if (type === 'empty' || side === 'inside') return isGroup(node.kind) ? { parent: node.id } : null;
  if (side === 'after' && isGroup(node.kind) && target.open) return { parent: node.id, index: 0 };
  const siblings = node.parent ? nodes[node.parent]?.children : undefined;
  if (!node.parent || !siblings) return null;
  return { parent: node.parent, index: siblings.indexOf(node.id) + (side === 'after' ? 1 : 0) };
}

/** The new position when pushing the selected rows up or down one step, computed on visible rows. */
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
  // Treated as closed, because passing an open folder means landing below it rather than inside.
  return next && !moving.includes(next.node.id)
    ? dropSpot({ ...next, open: false }, step < 0 ? 'before' : 'after', moving, nodes, order)
    : null;
}
