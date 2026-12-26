import { create } from 'zustand';
import type { TreeNode, TreeView } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { onEngine } from './events';

/** ID của file giữ biến toàn cục. File này luôn có và không đổi tên được. */
export const GLOBALS = 'globals';

/** Cây của workspace, trải phẳng theo ID để sửa một nhánh không phải vẽ lại cả cây. */
export const useTree = create<{
  collections: string[];
  environments: string[];
  nodes: Record<string, TreeNode>;
}>(() => ({ collections: [], environments: [], nodes: {} }));

export function fillTree({ collections, environments, nodes }: TreeView): void {
  useTree.setState({ collections, environments, nodes: nodes as Record<string, TreeNode> });
}

export async function reloadTree(): Promise<void> {
  fillTree(await call('workspace.tree'));
}

onEngine('resync', () => void reloadTree());
onEngine('itemsChanged', async ({ added, changed, removed, moved }) => {
  if (added.length || removed.length || moved) return reloadTree();
  const list = await call('workspace.nodes', { ids: changed });
  useTree.setState(({ nodes }) => ({
    nodes: { ...nodes, ...Object.fromEntries(list.map((node) => [node.id, node])) },
  }));
});

export function nodeOf(id: string | null | undefined): TreeNode | undefined {
  return id ? useTree.getState().nodes[id] : undefined;
}

export const nameOf = ({ id, name }: Pick<TreeNode, 'id' | 'name'>): string =>
  id === GLOBALS ? t('Biến toàn cục') : name;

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
