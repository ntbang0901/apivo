import type { FocusedText } from '@/editor/focused';
import { putBack } from '@/editor/textActions';
import { t } from '@/i18n';
import { docOf, editDoc, type OpenDoc, rewrite } from '@/state/docs';
import { toast } from '@/ui/toast';
import { saveToVariable } from '../parts/SaveValue';
import { undoable } from '../parts/undo';
import { countSame, replaceSame } from './sameValue';

/** Stores the selected text into a variable, then uses the variable right there. */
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
  // The selection may be only part of a longer value, so it is replaced on its own.
  const isUsed = putBack(field, value, saved.name);
  if (isUsed === false) {
    toast(t('The script was left as it is'), {
      kind: 'warn',
      description: t('Select a whole string or number to have it replaced with the variable.'),
    });
  }
  if (before) replaceOthers(before, value, saved.name, isUsed ? 1 : 0);
}

/** `before` is the request before the selection changed, so undo restores that too. */
function replaceOthers(before: OpenDoc, value: string, name: string, replaced: number): void {
  const { id } = before;
  const current = docOf(id);
  if (!current) return;
  const count = replaced + countSame(current.doc, value);
  editDoc(id, (doc) => replaceSame(doc, value, `{{${name}}}`));
  const after = docOf(id)?.doc;
  undoable(t('Replaced {count} {count:place|places} with {{{name}}}', { count, name }), () => {
    const now = docOf(id);
    if (now && now.doc === after) rewrite({ ...now, doc: before.doc });
    else toast(t('The request has been edited since, so this cannot be undone'), { kind: 'warn' });
  });
}
