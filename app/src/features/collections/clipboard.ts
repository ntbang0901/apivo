import type { Spot } from '@/engine/api';
import { nodeOf, outermost, useTree } from '@/state/tree';
import { copyInto, linkInto, move } from './actions';

interface Clipboard {
  ids: string[];
  isCut: boolean;
}

let clipboard: Clipboard | null = null;

export function copyItems(ids: string[], isCut = false): void {
  if (ids.length) clipboard = { ids: outermost(ids), isCut };
}

const known = (ids: string[]) => ids.filter((id) => nodeOf(id));
const areRoots = (ids: string[]) => ids.some((id) => nodeOf(id)?.kind === 'collection');

export function canPaste(target: string): boolean {
  const node = nodeOf(target);
  const ids = known(clipboard?.ids ?? []);
  if (!node || !ids.length) return false;
  return areRoots(ids) ? node.kind === 'collection' : true;
}

/** Trong thư mục đang chọn, hoặc ngay dưới request đang chọn. */
function placeFor(target: string, areRoots: boolean): Spot {
  const node = nodeOf(target);
  if (areRoots) return { index: useTree.getState().collections.indexOf(target) + 1 };
  if (node?.kind !== 'request' || !node.parent) return { parent: target };
  const siblings = nodeOf(node.parent)?.children ?? [];
  return { parent: node.parent, index: siblings.indexOf(target) + 1 };
}

/** Dán thành những bản đi theo bản gốc: bản gốc đổi thì chúng đổi theo. */
export async function pasteLinked(target: string): Promise<void> {
  const ids = known(clipboard?.ids ?? []);
  if (canPaste(target)) await linkInto(ids, placeFor(target, areRoots(ids)));
}

export async function paste(target: string): Promise<void> {
  if (!clipboard || !canPaste(target)) return;
  const { ids, isCut } = clipboard;
  const place = placeFor(target, areRoots(known(ids)));
  if (isCut) {
    clipboard = null;
    await move(known(ids), place);
  } else {
    await copyInto(known(ids), place);
  }
}
