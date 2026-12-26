import type { Spot } from '@/engine/api';
import { nodeOf, outermost, useTree } from '@/state/tree';
import { copyInto, move } from './actions';

interface Clipboard {
  ids: string[];
  isCut: boolean;
}

let clipboard: Clipboard | null = null;

export function copyItems(ids: string[], isCut = false): void {
  if (ids.length) clipboard = { ids: outermost(ids), isCut };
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
