import type { Kind, RunConfig, TreeNode } from '@/engine/api';
import { isItem, pathTo } from '@/state/tree';
import { namedOr } from '@/ui/ItemName';

type Nodes = Record<string, TreeNode>;

/** A request that can run, with its tags and those of every level holding it. */
export interface Candidate {
  node: TreeNode;
  /** ID of the collection holding it. */
  root: string;
  /** Folders from the outside in, not counting the collection. */
  folders: TreeNode[];
  tags: string[];
}

/** Every leaf item in the chosen items, in tree order. */
function itemsIn(targets: string[], nodes: Nodes): Candidate[] {
  const wanted = new Set(targets);
  const roots = new Set(targets.flatMap((id) => pathTo(id, nodes)[0]?.id ?? []));
  const found: Candidate[] = [];
  const walk = (
    id: string,
    root: string,
    above: Candidate['folders'],
    tags: string[],
    inside: boolean,
  ) => {
    const node = nodes[id];
    if (!node) return;
    const isInside = inside || wanted.has(id);
    const all = node.tags.length ? [...tags, ...node.tags] : tags;
    if (isItem(node.kind)) {
      if (isInside) found.push({ node, root, folders: above, tags: all });
      return;
    }
    const folders = id === root ? above : [...above, node];
    for (const child of node.children) walk(child, root, folders, all, isInside);
  };
  for (const root of roots) walk(root, root, [], [], false);
  return found;
}

/** Every request in the chosen items, in tree order. */
export const candidatesIn = (targets: string[], nodes: Nodes): Candidate[] =>
  itemsIn(targets, nodes).filter(({ node }) => node.kind === 'request');

/** The number of items per kind a whole run will skip, since only HTTP requests can run. */
export function passedOver(targets: string[], nodes: Nodes, config: RunConfig): [Kind, number][] {
  const others = itemsIn(targets, nodes).filter(({ node }) => node.kind !== 'request');
  const counts = new Map<Kind, number>();
  for (const { node } of planOf(others, config)) {
    if (!config.skip.includes(node.id)) counts.set(node.kind, (counts.get(node.kind) ?? 0) + 1);
  }
  return [...counts];
}

/**
 * A request not in `order` stands right after the one preceding it in the tree. Must produce exactly what
 * `in_order` does in the engine.
 */
export function inOrder<T>(list: T[], order: string[], idOf: (item: T) => string): T[] {
  if (!order.length) return list;
  const places = new Map(order.map((id, index) => [id, index]));
  let last = -1;
  return list
    .map((item, index) => {
      const own = places.get(idOf(item));
      last = own ?? last;
      return { item, index, last, isNew: own === undefined };
    })
    .sort((a, b) => a.last - b.last || Number(a.isNew) - Number(b.isNew) || a.index - b.index)
    .map(({ item }) => item);
}

/** Each collection runs fully before the next, so reordering stays within one collection. */
export function planOf(candidates: Candidate[], { order, tags, skipTags }: RunConfig): Candidate[] {
  const has = (own: string[], wanted: string[]) => wanted.some((tag) => own.includes(tag));
  const roots = [...new Set(candidates.map(({ root }) => root))];
  return roots
    .flatMap((root) =>
      inOrder(
        candidates.filter((one) => one.root === root),
        order,
        ({ node }) => node.id,
      ),
    )
    .filter((one) => (!tags.length || has(one.tags, tags)) && !has(one.tags, skipTags));
}

export type Line =
  | { type: 'group'; key: string; id: string; names: string[]; ids: string[] }
  | { type: 'request'; key: string; candidate: Candidate; at: number; inside: boolean };

/** Each contiguous stretch of the same folder stands under a folder name row. */
export function linesOf(plan: Candidate[], nodes: Nodes): Line[] {
  const hasRoots = new Set(plan.map(({ root }) => root)).size > 1;
  const lines: Line[] = [];
  let place = '';
  let ids: string[] = [];
  plan.forEach((candidate, at) => {
    const { node, root, folders } = candidate;
    const inner = folders.at(-1)?.id ?? (hasRoots ? root : '');
    if (inner !== place) {
      place = inner;
      ids = [];
      const names = folders.map(({ name }) => namedOr(name));
      if (hasRoots) names.unshift(namedOr(nodes[root]?.name));
      if (inner) lines.push({ type: 'group', key: `${inner} ${at}`, id: inner, names, ids });
    }
    ids.push(node.id);
    lines.push({ type: 'request', key: node.id, candidate, at, inside: inner !== '' });
  });
  return lines;
}

/** The new order when moving `ids` before `before`, or to the end when `before` is empty. */
export function moved(all: string[], ids: string[], before: string | null): string[] {
  const rest = all.filter((id) => !ids.includes(id));
  const at = before === null ? rest.length : rest.indexOf(before);
  // Dropping onto one of the rows being dragged changes nothing.
  if (at < 0) return all;
  return [...rest.slice(0, at), ...all.filter((id) => ids.includes(id)), ...rest.slice(at)];
}

/** Adds or removes these items in a list. */
export const toggled = (list: string[], items: string[], on: boolean) =>
  on ? [...new Set([...list, ...items])] : list.filter((one) => !items.includes(one));
