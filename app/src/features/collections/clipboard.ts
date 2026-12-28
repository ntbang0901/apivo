import type { Spot } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt, describeItems } from '@/features/parts/items';
import { t } from '@/i18n';
import { useSession, workspaceTitle } from '@/state/session';
import { isGroup, isItem, nodeOf, outermost, useTree } from '@/state/tree';
import { copyInto, linkInto, move } from './actions';
import { askBeforePaste, mustAsk } from './transfer/PasteDialog';
import { transfer } from './transfer/run';
import { revealItem } from './view';

interface Clipboard {
  ids: string[];
  /** Tên của phần tử đầu, vì sang workspace khác thì không tra được nữa. */
  name: string;
  isCut: boolean;
  /** Là collection, nên chỉ dán được ở cấp ngoài cùng. */
  areRoots: boolean;
  /** Workspace đang chứa chúng. Vẫn dán được sau khi mở workspace khác. */
  workspace: { id: string; path: string } | null;
}

let clipboard: Clipboard | null = null;

export function copyItems(ids: string[], isCut = false): void {
  if (!ids.length) return;
  const areRoots = ids.some((id) => nodeOf(id)?.kind === 'collection');
  const { workspace } = useSession.getState();
  const items = outermost(ids);
  clipboard = { ids: items, name: describeItems(items).name, isCut, areRoots, workspace };
}

const isFromHere = ({ workspace }: Clipboard) =>
  workspace?.id === useSession.getState().workspace?.id;

/** Những gì còn dán được: thứ đã bị xóa khỏi workspace này thì thôi. */
function contents(): Clipboard | null {
  if (!clipboard || !isFromHere(clipboard)) return clipboard;
  const ids = clipboard.ids.filter((id) => nodeOf(id));
  return ids.length ? { ...clipboard, ids } : null;
}

/** `target` trống là cấp ngoài cùng của cây. */
export function canPaste(target: string | null): boolean {
  const found = contents();
  if (!found) return false;
  return found.areRoots ? !target || nodeOf(target)?.kind === 'collection' : target !== null;
}

/** Chỉ request HTTP có bản theo bản gốc, và chỉ trong cùng một workspace. */
export function canPasteLinked(target: string): boolean {
  if (!clipboard || !isFromHere(clipboard) || !canPaste(target)) return false;
  return clipboard.ids.some((id) => {
    const kind = nodeOf(id)?.kind;
    return kind === 'request' || isGroup(kind);
  });
}

/** Trong thư mục đang chọn, hoặc ngay dưới request đang chọn. */
function placeFor(target: string | null, areRoots: boolean): Spot {
  if (!target) return {};
  const node = nodeOf(target);
  if (areRoots) return { index: useTree.getState().collections.indexOf(target) + 1 };
  if (!node || !isItem(node.kind) || !node.parent) return { parent: target };
  const siblings = nodeOf(node.parent)?.children ?? [];
  return { parent: node.parent, index: siblings.indexOf(target) + 1 };
}

/** Dán thành những bản đi theo bản gốc: bản gốc đổi thì chúng đổi theo. */
export async function pasteLinked(target: string): Promise<void> {
  const found = contents();
  if (found && canPasteLinked(target)) await linkInto(found.ids, placeFor(target, found.areRoots));
}

export async function paste(target: string | null): Promise<void> {
  const found = contents();
  if (!found || !canPaste(target)) return;
  const place = placeFor(target, found.areRoots);
  if (!isFromHere(found)) return pasteFromElsewhere(found, place);
  if (!found.isCut) return copyInto(found.ids, place);
  clipboard = null;
  await move(found.ids, place);
}

async function pasteFromElsewhere(found: Clipboard, place: Spot): Promise<void> {
  const { ids, name, isCut, workspace } = found;
  if (!workspace) return;
  const from = workspace.path;
  const needs = await attempt(t("Couldn't paste"), () => call('item.needs', { ids, from }));
  if (!needs) return;
  const environments = mustAsk(needs) ? await askBeforePaste(needs) : [];
  if (!environments) return;
  const here = workspaceTitle(useSession.getState().workspace);
  const pasted = await transfer({ ids, name, from, place, environments, isMove: isCut }, here);
  if (!pasted) return;
  if (isCut) clipboard = null;
  for (const id of pasted) revealItem(id);
}
