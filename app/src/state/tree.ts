import { create } from 'zustand';
import type { Kind, TreeNode, TreeView } from '@/engine/api';
import { call, whileHere } from '@/engine/client';
import { t } from '@/i18n';
import { namedOr } from '@/ui/ItemName';
import { onEngine } from './events';

/** ID của file giữ biến toàn cục. File này luôn có và không đổi tên được. */
export const GLOBALS = 'globals';

/** Mục lá của collection: đứng trong cây như một request, không chứa gì. */
const ITEMS: Kind[] = ['request', 'websocket', 'grpc'];

export const isItem = (kind: Kind | undefined): boolean =>
  kind !== undefined && ITEMS.includes(kind);

export const isGroup = (kind: Kind | undefined): boolean =>
  kind === 'collection' || kind === 'folder';

/** Cây của workspace, trải phẳng theo ID để sửa một nhánh không phải vẽ lại cả cây. */
export const useTree = create<{
  collections: string[];
  environments: string[];
  datasets: string[];
  mocks: string[];
  nodes: Record<string, TreeNode>;
}>(() => ({ collections: [], environments: [], datasets: [], mocks: [], nodes: {} }));

/** Số lần cây được thay cả, để biết một câu trả lời đang chờ đã cũ. */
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
 * Đọc lại cả cây. Gọi lúc đang đọc thì chờ đọc thêm đúng một lượt nữa, vì lượt đang đọc có thể chưa
 * thấy thay đổi vừa rồi.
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
  // Trong lúc chờ, một workspace khác đã được mở và mang theo cây của nó.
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

/** Quá lâu mà cây chưa đổi thì tin báo đã lạc, không đợi nữa. */
const TREE_WAIT = 2000;

/**
 * Đợi cây thấy được thay đổi vừa xin. Phần ruột trả lời trước khi cây được đọc lại, nên làm ngay thì
 * phần tử mới chưa có cha, có tên. `false` khi đợi không được, hoặc cây của workspace khác đã tới.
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

/** Từ collection xuống tới chính phần tử đó. */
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

/** Bỏ những phần tử đã nằm trong một phần tử khác cũng được chọn. */
export function outermost(ids: string[], nodes = useTree.getState().nodes): string[] {
  const chosen = new Set(ids);
  return ids.filter((id) => {
    for (let at = nodes[id]?.parent; at; at = nodes[at]?.parent) if (chosen.has(at)) return false;
    return true;
  });
}

/** Phần tử và mọi thứ bên trong, theo thứ tự hiện trong cây. */
export function everythingIn(id: string, nodes = useTree.getState().nodes): TreeNode[] {
  const node = nodes[id];
  return node ? [node, ...node.children.flatMap((child) => everythingIn(child, nodes))] : [];
}
