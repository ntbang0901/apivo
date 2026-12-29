import { t } from '@/i18n';
import { save } from '@/shell/saving';
import { docOf } from '@/state/docs';
import { hasUnsaved } from '@/state/drafts';
import { everythingIn } from '@/state/tree';
import { confirm } from '@/ui/dialogs';
import { describeItems } from './items';

/**
 * Asks, then saves unsaved text in these items, for work that only reads file content. `alone` are items
 * counted by themselves, not what is inside. `false` when the user changes their mind or saving fails.
 */
export async function saveFirst(
  ids: string[],
  why: string,
  alone: string[] = [],
): Promise<boolean> {
  const inside = ids.flatMap((id) => everythingIn(id).map((node) => node.id));
  const unsaved = [...new Set([...inside, ...alone])].filter((id) => hasUnsaved(docOf(id)));
  if (!unsaved.length) return true;
  const { name, count } = describeItems(unsaved);
  const isAgreed = await confirm({
    title:
      count === 1
        ? t('“{name}” has unsaved changes', { name })
        : t('{count} {count:item has|items have} unsaved changes', { count }),
    message: why,
    confirmLabel: t('Save and continue'),
  });
  if (!isAgreed) return false;
  for (const id of unsaved) if (!(await save(id))) return false;
  return true;
}
