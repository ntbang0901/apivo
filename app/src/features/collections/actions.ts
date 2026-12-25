import type { Doc, Spot } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt, createItem, duplicateItems, moveItems, outermost } from '@/features/parts/items';
import { t } from '@/i18n';
import { showArea } from '@/shell/areas';
import { blankCollection, blankFolder, blankRequest } from '@/state/blank';
import { openItem } from '@/state/tabs';
import { nodeOf, useTree } from '@/state/tree';
import { revealItem, setOpen, useTreeView } from './view';

/** Tạo xong thì cho đặt tên ngay tại chỗ trong cây. */
async function createAndName(doc: Doc, place: Spot): Promise<void> {
  showArea('sidebar', 'collections');
  const id = await createItem(doc, place);
  if (!id) return;
  revealItem(id);
  useTreeView.setState({ renaming: id });
}

export const addCollection = () =>
  createAndName({ kind: 'collection', ...blankCollection(t('Collection mới')) }, {});

export const addFolder = (parent: string) =>
  createAndName({ kind: 'folder', ...blankFolder(t('Folder mới')) }, { parent });

export async function addRequest(parent: string): Promise<void> {
  const id = await createItem({ kind: 'request', ...blankRequest() }, { parent });
  if (!id) return;
  revealItem(id);
  openItem(id);
}

export async function duplicate(ids: string[]): Promise<void> {
  for (const copy of await duplicateItems(ids)) revealItem(copy);
}

export async function move(ids: string[], place: Spot): Promise<void> {
  await moveItems(ids, place);
  if (place.parent) setOpen([place.parent], true);
}

export async function copyInto(ids: string[], place: Spot): Promise<void> {
  await attempt(t('Chưa dán được'), async () => {
    let { index } = place;
    for (const id of outermost(ids)) {
      const tree = await call('item.tree', { id });
      const spot = index === undefined ? place : { ...place, index: index++ };
      const { id: copy } = await call('item.insert', { tree, place: spot });
      revealItem(copy);
    }
  });
}

/** Chuyển cả danh sách con về cuối theo thứ tự tên, trong một lần ghi. */
export async function sortByName(id: string): Promise<void> {
  const { nodes } = useTree.getState();
  const children = nodes[id]?.children ?? [];
  const rank = (child: string) => (nodes[child]?.kind === 'folder' ? 0 : 1);
  const name = (child: string) => nodes[child]?.name ?? '';
  const compare = new Intl.Collator('vi', { numeric: true, sensitivity: 'base' }).compare;
  const ids = children.toSorted((a, b) => rank(a) - rank(b) || compare(name(a), name(b)));
  await move(ids, { parent: id });
}

interface Clipboard {
  ids: string[];
  isCut: boolean;
}

let clipboard: Clipboard | null = null;

export function copyItems(ids: string[], isCut = false): void {
  clipboard = { ids: outermost(ids), isCut };
}

const known = (ids: string[]) => ids.filter((id) => nodeOf(id));

export function canPaste(target: string): boolean {
  const node = nodeOf(target);
  const ids = known(clipboard?.ids ?? []);
  if (!node || !ids.length) return false;
  const areRoots = ids.some((id) => nodeOf(id)?.kind === 'collection');
  return areRoots ? node.kind === 'collection' : true;
}

/** Dán vào trong thư mục đang chọn, hoặc ngay dưới request đang chọn. */
export async function paste(target: string): Promise<void> {
  const node = nodeOf(target);
  if (!clipboard || !node || !canPaste(target)) return;
  const { ids, isCut } = clipboard;
  const areRoots = known(ids).some((id) => nodeOf(id)?.kind === 'collection');
  const siblings = node.parent ? (nodeOf(node.parent)?.children ?? []) : [];
  const place: Spot = areRoots
    ? { index: useTree.getState().collections.indexOf(target) + 1 }
    : node.kind === 'request' && node.parent
      ? { parent: node.parent, index: siblings.indexOf(target) + 1 }
      : { parent: target };
  if (isCut) {
    clipboard = null;
    await move(known(ids), place);
  } else {
    await copyInto(known(ids), place);
  }
}
