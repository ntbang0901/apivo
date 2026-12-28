import { t } from '@/i18n';
import { save } from '@/shell/saving';
import { docOf } from '@/state/docs';
import { hasUnsaved } from '@/state/drafts';
import { everythingIn } from '@/state/tree';
import { confirm } from '@/ui/dialogs';
import { describeItems } from './items';

/**
 * Hỏi rồi lưu chữ chưa lưu trong các phần tử này, cho những việc chỉ đọc nội dung trong file.
 * `alone` là những phần tử chỉ tính chính nó, không tính thứ bên trong. `false` khi người dùng đổi ý
 * hoặc lưu không được.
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
