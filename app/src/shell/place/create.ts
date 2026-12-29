import { call } from '@/engine/client';
import { t } from '@/i18n';
import { blankCollection, blankFolder } from '@/state/blank';
import { nodeOf, whenTree } from '@/state/tree';
import { toastError } from '@/ui/toast';

/**
 * Creates a folder in `parent`, or a collection without one. On failure it has reported and returns `null`.
 */
export async function createPlace(name: string, parent: string | null): Promise<string | null> {
  try {
    const { id } = parent
      ? await call('item.create', {
          doc: { kind: 'folder', ...blankFolder(name) },
          place: { parent },
        })
      : await call('item.create', {
          doc: { kind: 'collection', ...blankCollection(name) },
          place: {},
        });
    await whenTree(() => Boolean(nodeOf(id)));
    return id;
  } catch (error) {
    toastError(t("Couldn't create it"), error);
    return null;
  }
}
