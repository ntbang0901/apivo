import type { RequestDoc } from '@/engine/api';
import { docOf } from '@/state/docs';
import { activeItem, openNewRequest } from '@/state/tabs';
import { isGroup, isItem, nodeOf } from '@/state/tree';

/** A new request sits beside the open one, to use that collection's variables and authorization. */
export function parentForNew(): string | null {
  const id = activeItem();
  const node = nodeOf(id);
  if (!node) return docOf(id ?? '')?.parent ?? null;
  if (isItem(node.kind)) return node.parent;
  return isGroup(node.kind) ? node.id : null;
}

export const startRequest = (request: Partial<RequestDoc> = {}): string =>
  openNewRequest(request, parentForNew());
