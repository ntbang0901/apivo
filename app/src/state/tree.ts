import { create } from 'zustand';
import type { Kind, TreeNode, TreeView } from '@/engine/api';
import { call, whileHere } from '@/engine/client';
import { t } from '@/i18n';
import { namedOr } from '@/ui/ItemName';
import { onEngine } from './events';

/** ID of the file holding global variables. It always exists and cannot be renamed. */
export const GLOBALS = 'globals';

/** A collection's leaf item: stands in the tree like a request and holds nothing. */
const ITEMS: Kind[] = ['request', 'websocket', 'grpc'];

export const isItem = (kind: Kind | undefined): boolean =>
  kind !== undefined && ITEMS.includes(kind);

export const isGroup = (kind: Kind | undefined): boolean =>
  kind === 'collection' || kind === 'folder';

/** The workspace tree, flattened by ID so editing a branch does not redraw it all. */
export const useTree = create<{
  collections: string[];
  environments: string[];
  datasets: string[];
  mocks: string[];
  nodes: Record<string, TreeNode>;
}>(() => ({ collections: [], environments: [], datasets: [], mocks: [], nodes: {} }));

/** The number of times the tree was replaced, to know a pending answer is stale. */
let fills = 0;

export function fillTree(tree: TreeView): void {
  const { collections, environments, datasets = [], mocks, nodes } = tree;
  fills += 1;
  const found = nodes as Record<string, TreeNode>;
  useTree.setState({ collections, environments, datasets, mocks, nodes: found });
}

let reading: Promise<void> | null = null;
let waiting: Promise<void> | null = null;

/**
 * Reads the whole tree again. Called during a read it waits for exactly one more, since the running read may
 * miss the latest change.
 */
export function reloadTree(): Promise<void> {
  if (reading) {
    waiting ??= reading
      .catch(() => {})
      .then(() => {
        waiting = null;
        return reloadTree();
      });
    return waiting;
  }
  reading = readTree().finally(() => {
    reading = null;
  });
  return reading;
}

async function readTree(): Promise<void> {
  const before = fills;
  const tree = await call('workspace.tree');
  // While waiting, another workspace was opened and brought its own tree.
  if (fills === before) fillTree(tree);
}

async function readNodes(ids: string[]): Promise<void> {
  const list = await call('workspace.nodes', { ids });
  useTree.setState(({ nodes }) => ({
    nodes: { ...nodes, ...Object.fromEntries(list.map((node) => [node.id, node])) },
  }));
}

// If a background read fails the old tree is still there. A moved folder has its own notice at the top of the
// window.
const unheard = () => {};
onEngine('resync', () => void reloadTree().catch(unheard));
onEngine('itemsChanged', ({ added, changed, removed, moved }) => {
  const isWhole = added.length || removed.length || moved || reading;
  void (isWhole ? reloadTree() : readNodes(changed)).catch(unheard);
});

/** The tree unchanged after this long means the event was lost; stop waiting. */
const TREE_WAIT = 2000;

/**
 * Waits for the tree to see the change just asked for. The engine answers before the tree is reread, so
 * acting at once the new item has no parent or name. `false` when waiting failed, or another workspace's tree
 * arrived.
 */
export function whenTree(isReady: () => boolean): Promise<boolean> {
  if (isReady()) return Promise.resolve(true);
  const isHere = whileHere();
  return new Promise((resolve) => {
    const finish = (found: boolean) => {
      clearTimeout(timer);
      stop();
      resolve(found);
    };
    const timer = setTimeout(() => finish(false), TREE_WAIT);
    const stop = useTree.subscribe(() => {
      if (!isHere()) finish(false);
      else if (isReady()) finish(true);
    });
  });
}

export function nodeOf(id: string | null | undefined): TreeNode | undefined {
  return id ? useTree.getState().nodes[id] : undefined;
}

export const nameOf = ({ id, name }: Pick<TreeNode, 'id' | 'name'>): string =>
  id === GLOBALS ? t('Globals') : namedOr(name);

/** From the collection down to the item itself. */
export function pathTo(id: string, nodes = useTree.getState().nodes): TreeNode[] {
  const path: TreeNode[] = [];
  for (let node = nodes[id]; node; node = node.parent ? nodes[node.parent] : undefined) {
    path.unshift(node);
  }
  return path;
}

export function isInside(id: string, container: string): boolean {
  return pathTo(id).some((node) => node.id === container);
}

/** Drops items already inside another selected item. */
export function outermost(ids: string[], nodes = useTree.getState().nodes): string[] {
  const chosen = new Set(ids);
  return ids.filter((id) => {
    for (let at = nodes[id]?.parent; at; at = nodes[at]?.parent) if (chosen.has(at)) return false;
    return true;
  });
}

/** The item and everything inside, in tree order. */
export function everythingIn(id: string, nodes = useTree.getState().nodes): TreeNode[] {
  const node = nodes[id];
  return node ? [node, ...node.children.flatMap((child) => everythingIn(child, nodes))] : [];
}
