import type { ConsoleEntry } from '@/engine/api';
import { docOf } from '@/state/docs';
import { tabOfSend } from '@/state/send';
import { nodeOf } from '@/state/tree';

/** Request đã sinh ra dòng này. `null` khi nó đã bị xóa, hoặc bản nháp đã đóng. */
export function sourceOf({ item, send }: ConsoleEntry): { id: string; name: string } | null {
  const node = nodeOf(item);
  if (node) return node;
  const tab = tabOfSend(send);
  const doc = tab && docOf(tab)?.doc;
  return doc ? { id: tab, name: doc.name } : null;
}
