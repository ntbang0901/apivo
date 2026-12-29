import type { ConsoleEntry } from '@/engine/api';
import { docOf } from '@/state/docs';
import { tabOfSend } from '@/state/send';
import { nodeOf } from '@/state/tree';

/** The request that produced this line. `null` when it was deleted or the draft closed. */
export function sourceOf({ item, send }: ConsoleEntry): { id: string; name: string } | null {
  const node = nodeOf(item);
  if (node) return node;
  const tab = tabOfSend(send);
  const doc = tab && docOf(tab)?.doc;
  return doc ? { id: tab, name: doc.name } : null;
}
