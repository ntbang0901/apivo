import type { TreeNode, TreeView } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { leftBehind } from '@/features/parts/leftBehind';
import { undoable } from '@/features/parts/undo';
import { t } from '@/i18n';
import { showArea } from '@/shell/areas';
import { openItem } from '@/state/tabs';
import { isItem, reloadTree } from '@/state/tree';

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
  return inside + Number(isItem(node.kind));
}

/** Chép sang workspace đang mở rồi cho người dùng thấy ngay chỗ của chúng. */
export async function take({ name, path }: Source, wanted: TreeNode[]): Promise<void> {
  const { ids, created, secrets, files, kept } = await call('item.copyTo', {
    ids: wanted.map(({ id }) => id),
    from: path,
    place: {},
  });
  await reloadTree();
  const hasCollection = wanted.some(({ kind }) => kind === 'collection');
  showArea('sidebar', hasCollection ? 'collections' : 'environments');
  const [only] = ids;
  if (only && ids.length === 1) openItem(only);
  undoable(
    t('Added {count} {count:item|items} from {name}', { count: ids.length, name }),
    () =>
      attempt(t("Couldn't undo"), () =>
        call('item.undoTransfer', { from: path, created, trash: [], files }),
      ),
    { description: leftBehind(secrets, 0, kept) },
  );
}
