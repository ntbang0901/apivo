import type { Kind } from '@/engine/api';
import { docOf } from '@/state/docs';
import { openItem } from '@/state/tabs';
import { pick } from './state';

export const isInView = (kind: Kind, pointer: string): boolean =>
  kind === 'dataset' && /^\/views\/\d+\/query$/.test(pointer);

/** Opens the dataset at the view holding this SQL. */
export function openInView(
  id: string,
  pointer: string,
  options: { preview: boolean },
): string | null {
  const doc = docOf(id)?.doc;
  const view = doc?.kind === 'dataset' && doc.views[Number(pointer.split('/')[2])];
  if (!view) return null;
  pick(id, { kind: 'view', id: view.id });
  openItem(id, options);
  return id;
}
