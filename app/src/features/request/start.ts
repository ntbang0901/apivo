import type { RequestDoc } from '@/engine/api';
import { docOf } from '@/state/docs';
import { activeItem, openNewRequest } from '@/state/tabs';
import { nodeOf } from '@/state/tree';

/** Request mới nằm cạnh request đang mở, để dùng luôn biến và xác thực của collection đó. */
export function startRequest(request: Partial<RequestDoc> = {}): string {
  const id = activeItem();
  const node = nodeOf(id);
  const place = node?.kind === 'request' ? node.parent : (node?.id ?? docOf(id ?? '')?.parent);
  return openNewRequest(request, node?.kind === 'environment' ? null : (place ?? null));
}
