import type { Doc, Spot, TreeNode } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt, createItem, duplicateItems, moveItems } from '@/features/parts/items';
import { leftBehind } from '@/features/parts/leftBehind';
import { undoable } from '@/features/parts/undo';
import { t } from '@/i18n';
import { showArea } from '@/shell/areas';
import { blankCollection, blankFolder, blankRequest } from '@/state/blank';
import { editedDocs } from '@/state/docs';
import { openItem } from '@/state/tabs';
import { nameOf, nodeOf, outermost } from '@/state/tree';
import { byName, revealItem, setOpen, useTreeView } from './view';

/** After creating, lets the user name it right in the tree. */
async function createAndName(doc: Doc, place: Spot): Promise<void> {
  showArea('sidebar', 'collections');
  const id = await createItem(doc, place);
  if (!id) return;
  revealItem(id);
  useTreeView.setState({ renaming: id });
}

export const addCollection = () =>
  createAndName({ kind: 'collection', ...blankCollection(t('New collection')) }, {});

export const addFolder = (parent: string) =>
  createAndName({ kind: 'folder', ...blankFolder(t('New folder')) }, { parent });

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
  if ((await moveItems(ids, place)) && place.parent) setOpen([place.parent], true);
}

export async function copyInto(ids: string[], place: Spot): Promise<void> {
  const copied = await attempt(t("Couldn't paste"), () =>
    call('item.copyTo', {
      ids: outermost(ids),
      place,
      environments: [],
      drafts: editedDocs(),
    }),
  );
  if (!copied) return;
  const title = t('Copied {count} {count:item|items}', { count: copied.ids.length });
  added(copied.ids, title, leftBehind(copied.secrets));
}

export async function linkInto(ids: string[], place: Spot): Promise<void> {
  const linked = await attempt(t("Couldn't paste"), () =>
    call('item.link', { ids: outermost(ids), place }),
  );
  const count = linked?.ids.length ?? 0;
  added(linked?.ids ?? [], t('Pasted {count} linked {count:copy|copies}', { count }));
}

function added(ids: string[], title: string, description?: string): void {
  if (!ids.length) return;
  for (const id of ids) revealItem(id);
  const undo = () => attempt(t("Couldn't undo"), () => call('item.remove', { ids }));
  undoable(title, undo, { description });
}

const METHODS = ['GET', 'POST', 'PUT', 'PATCH', 'DELETE', 'HEAD', 'OPTIONS'];

/** Item kinds without a method sort after all requests. */
const methodRank = ({ method }: TreeNode) => {
  if (method === null) return METHODS.length + 1;
  const known = METHODS.indexOf(method);
  return known < 0 ? METHODS.length : known;
};

const COMPARE = {
  name: (a: TreeNode, b: TreeNode) => byName(a.name, b.name),
  method: (a: TreeNode, b: TreeNode) =>
    methodRank(a) - methodRank(b) || byName(a.method ?? '', b.method ?? ''),
};

/** Sorts what is directly inside one folder, folders first. Done once, not kept sorted afterwards. */
export async function sortChildren(id: string, by: keyof typeof COMPARE): Promise<void> {
  const parent = nodeOf(id);
  if (!parent) return;
  const children = parent.children.flatMap((child) => nodeOf(child) ?? []);
  const rank = ({ kind }: TreeNode) => (kind === 'folder' ? 0 : 1);
  const sorted = children.toSorted((a, b) => rank(a) - rank(b) || COMPARE[by](a, b));
  if (sorted.every((node, index) => node === children[index])) return;
  const title =
    by === 'name'
      ? t('Sorted “{name}” by name', { name: nameOf(parent) })
      : t('Sorted “{name}” by method', { name: nameOf(parent) });
  await moveItems(
    sorted.map((node) => node.id),
    { parent: id },
    title,
  );
}
