import type { FocusedText } from '@/editor/focused';
import { t } from '@/i18n';
import { docOf, editDoc, rewrite } from '@/state/docs';
import { toast } from '@/ui/toast';
import { saveToVariable } from '../parts/SaveValue';
import { undoable } from '../parts/undo';
import { countSame, replaceSame } from './sameValue';

/** Cất chữ đang chọn vào một biến, rồi dùng biến ở đúng chỗ đó. */
export async function extract(field: FocusedText): Promise<void> {
  const value = field.selected();
  if (!value) return;
  const { item } = field;
  const doc = item === null ? undefined : docOf(item)?.doc;
  const same = doc?.kind === 'request' && field.use ? countSame(doc, value) : 0;
  const saved = await saveToVariable({
    id: item,
    name: field.hint(),
    value,
    others: Math.max(0, same - 1),
  });
  if (!saved) return;
  if (item !== null && saved.all) replaceAll(item, value, saved.name);
  else if (field.use?.(saved.name) === false) {
    toast(t('Script được giữ nguyên'), {
      kind: 'warn',
      description: t('Chọn trọn một chuỗi hoặc một số thì app mới thay được bằng biến.'),
    });
  }
}

function replaceAll(id: string, value: string, name: string): void {
  const before = docOf(id);
  if (!before) return;
  editDoc(id, (doc) => replaceSame(doc, value, `{{${name}}}`));
  const after = docOf(id)?.doc;
  undoable(
    t('Đã thay {count} chỗ bằng {{{name}}}', { count: countSame(before.doc, value), name }),
    () => {
      const now = docOf(id);
      if (now && now.doc === after) rewrite({ ...now, doc: before.doc });
      else toast(t('Request đã được sửa tiếp nên không hoàn tác được'), { kind: 'warn' });
    },
  );
}
