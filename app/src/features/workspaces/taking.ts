import type { TreeNode, TreeView } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { t } from '@/i18n';
import { showArea } from '@/shell/areas';
import { openItem } from '@/state/tabs';
import { reloadTree } from '@/state/tree';
import { toast } from '@/ui/toast';

export interface Source {
  name: string;
  path: string;
}

export const nodesIn = (tree: TreeView, ids: string[]): TreeNode[] =>
  ids.map((id) => tree.nodes[id]).filter((node) => node !== undefined);

/** Số request nằm trong một nhánh. */
export function requestsIn(tree: TreeView, id: string): number {
  const node = tree.nodes[id];
  if (!node) return 0;
  const inside = node.children.reduce((sum, child) => sum + requestsIn(tree, child), 0);
  return inside + Number(node.kind === 'request');
}

/** Chép sang workspace đang mở rồi cho người dùng thấy ngay chỗ của chúng. */
export async function take({ name, path }: Source, wanted: TreeNode[]): Promise<void> {
  const { ids } = await call('workspace.take', { path, ids: wanted.map(({ id }) => id) });
  await reloadTree();
  const hasCollection = wanted.some(({ kind }) => kind === 'collection');
  showArea('sidebar', hasCollection ? 'collections' : 'environments');
  const [only] = ids;
  if (only && ids.length === 1) openItem(only);
  toast(t('Đã thêm {count} mục từ {name}', { count: ids.length, name }), {
    kind: 'ok',
    action: {
      label: t('Hoàn tác'),
      run: () => void attempt(t('Chưa hoàn tác được'), () => call('item.remove', { ids })),
    },
  });
}
