import type { FocusedText } from '@/editor/focused';
import { putBack } from '@/editor/textActions';
import { t } from '@/i18n';
import { docOf, editDoc, type OpenDoc, rewrite } from '@/state/docs';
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
  const before = item !== null && saved.all ? docOf(item) : undefined;
  // Chỗ đang chọn có thể chỉ là một phần của giá trị dài hơn, nên nó được thay riêng.
  const isUsed = putBack(field, value, saved.name);
  if (isUsed === false) {
    toast(t('Script được giữ nguyên'), {
      kind: 'warn',
      description: t('Chọn trọn một chuỗi hoặc một số thì app mới thay được bằng biến.'),
    });
  }
  if (before) replaceOthers(before, value, saved.name, isUsed ? 1 : 0);
}

/** `before` là request trước khi chỗ đang chọn đổi, để hoàn tác trả lại cả chỗ đó. */
function replaceOthers(before: OpenDoc, value: string, name: string, replaced: number): void {
  const { id } = before;
  const current = docOf(id);
  if (!current) return;
  const count = replaced + countSame(current.doc, value);
  editDoc(id, (doc) => replaceSame(doc, value, `{{${name}}}`));
  const after = docOf(id)?.doc;
  undoable(t('Đã thay {count} chỗ bằng {{{name}}}', { count, name }), () => {
    const now = docOf(id);
    if (now && now.doc === after) rewrite({ ...now, doc: before.doc });
    else toast(t('Request đã được sửa tiếp nên không hoàn tác được'), { kind: 'warn' });
  });
}
