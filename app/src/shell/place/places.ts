import type { TreeNode } from '@/engine/api';
import { score } from '@/search/match';
import { isGroup } from '@/state/tree';

type Nodes = Record<string, TreeNode>;

/** The path from the top collection to this item, itself included. */
export function pathTo(id: string | null, nodes: Nodes): TreeNode[] {
  const path: TreeNode[] = [];
  for (let at = id ? nodes[id] : undefined; at; at = at.parent ? nodes[at.parent] : undefined) {
    path.unshift(at);
  }
  return path;
}

/** Nothing can be put into a folder that failed to read. */
export const canHold = (node: TreeNode): boolean => isGroup(node.kind) && !node.problem;

/** Collections and folders at every level whose names match the search, in tree order. */
export function findPlaces(query: string, collections: string[], nodes: Nodes): TreeNode[] {
  const inside = (id: string): TreeNode[] => {
    const node = nodes[id];
    if (!node || !canHold(node)) return [];
    const rest = node.children.flatMap(inside);
    return score(query, node.name) > 0 ? [node, ...rest] : rest;
  };
  return collections.flatMap(inside);
}

/** The tree without the `gone` items and everything inside them. */
export function withoutNodes(collections: string[], nodes: Nodes, gone: string[]) {
  const hidden = new Set(gone);
  const kept = (ids: string[]) => ids.filter((id) => !hidden.has(id));
  const trimmed = Object.fromEntries(
    Object.entries(nodes).map(([id, node]) => [id, { ...node, children: kept(node.children) }]),
  );
  return { collections: kept(collections), nodes: trimmed };
}
