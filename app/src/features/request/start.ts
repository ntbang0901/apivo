import type { RequestDoc } from '@/engine/api';
import { docOf } from '@/state/docs';
import { activeItem, openNewRequest } from '@/state/tabs';
import { isItem, nodeOf } from '@/state/tree';

/** Request mới nằm cạnh request đang mở, để dùng luôn biến và xác thực của collection đó. */
export function parentForNew(): string | null {
  const id = activeItem();
  const node = nodeOf(id);
  if (node?.kind === 'environment' || node?.kind === 'mock') return null;
  if (isItem(node?.kind)) return node?.parent ?? null;
  return node?.id ?? docOf(id ?? '')?.parent ?? null;
}

export const startRequest = (request: Partial<RequestDoc> = {}): string =>
  openNewRequest(request, parentForNew());
