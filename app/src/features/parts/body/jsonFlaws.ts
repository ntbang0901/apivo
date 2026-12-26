import { type Action, type Diagnostic, linter } from '@codemirror/lint';
import type { Text } from '@codemirror/state';
import type { EditorView } from '@codemirror/view';
import { charName, INVISIBLE, ODD_SPACE } from '@/editor/flaws';
import { t } from '@/i18n';

interface Flaw {
  from: number;
  to: number;
  kind: 'quote' | 'comma' | 'space';
  insert: string;
}

/**
 * Chuỗi, ghi chú và `{{biến}}` được bỏ qua; bên trong chúng không có gì là hỏng. Ngoặc đơn cong còn
 * là dấu phẩy trên của tiếng Anh, nên chỗ đóng phải đứng trước dấu của JSON.
 */
const TOKEN = new RegExp(
  [
    '"(?:[^"\\\\\\n]|\\\\.)*"?',
    '//[^\\n]*',
    '/\\*[\\s\\S]*?\\*/',
    '\\{\\{[^{}"\\n]*\\}\\}',
    '[“”„‟]([^“”„‟\\n]*)[“”„‟]?',
    '[‘’‚‛]([^\\n]{0,2000}?)[‘’‛](?=\\s*(?:[:,}\\]]|$))',
    `([${INVISIBLE}${ODD_SPACE}]+)`,
    ',',
  ].join('|'),
  'g',
);
const CLOSING = /^(?:\s|\/\/[^\n]*|\/\*[\s\S]*?\*\/)*[}\]]/;

/** Những lỗi hay gặp khi chép JSON từ chat, trang web hay từ code. */
export function findFlaws(text: string): Flaw[] {
  const flaws: Flaw[] = [];
  for (const match of text.matchAll(TOKEN)) {
    const { 0: token, 1: inDouble, 2: inSingle, 3: space, index: from } = match;
    const to = from + token.length;
    const inside = inDouble ?? inSingle;
    if (inside !== undefined) {
      const isClosed = token.length > inside.length + 1;
      const insert = isClosed ? JSON.stringify(inside) : `"${inside}`;
      flaws.push({ from, to, kind: 'quote', insert });
    } else if (space !== undefined) {
      const insert = new RegExp(`[${ODD_SPACE}]`).test(space) ? ' ' : '';
      flaws.push({ from, to, kind: 'space', insert });
    } else if (token === ',' && CLOSING.test(text.slice(to, to + LOOK_AHEAD))) {
      flaws.push({ from, to, kind: 'comma', insert: '' });
    }
  }
  return flaws;
}

const LOOK_AHEAD = 2000;
/** Body lớn hơn thế thì thường được sinh ra bằng máy, dò theo từng phím gõ chỉ làm chậm. */
const MOST = 2_000_000;
/** Dán nhầm một file lớn thì đánh dấu vài trăm chỗ đầu là đủ. */
const MOST_MARKS = 300;

const known = new WeakMap<Text, Flaw[]>();

/** Dời con trỏ thôi thì không phải dò lại cả body. */
export function flawsIn(doc: Text): Flaw[] {
  const old = known.get(doc);
  if (old) return old;
  const flaws = doc.length > MOST ? [] : findFlaws(doc.toString());
  known.set(doc, flaws);
  return flaws;
}

/** Sửa hết trong một lần, để hoàn tác cũng chỉ một lần. */
export function fixAll(view: EditorView): void {
  view.dispatch({ changes: flawsIn(view.state.doc), userEvent: 'input.fix' });
}

function wordsFor(kind: Flaw['kind'], text: string): { message: string; fix: string } {
  switch (kind) {
    case 'quote':
      return {
        message: t('JSON chỉ nhận ngoặc kép thẳng, đây là ngoặc cong.'),
        fix: t('Đổi thành ngoặc thẳng'),
      };
    case 'comma':
      return {
        message: t('Dấu phẩy thừa, ngay sau nó là dấu đóng ngoặc.'),
        fix: t('Bỏ dấu phẩy này'),
      };
    case 'space':
      return { message: t('JSON không nhận {what}.', { what: charName(text) }), fix: t('Sửa hộ') };
  }
}

function diagnose({ state }: EditorView): Diagnostic[] {
  const flaws = flawsIn(state.doc);
  const all: Action = { name: t('Sửa cả {count} chỗ', { count: flaws.length }), apply: fixAll };
  return flaws.slice(0, MOST_MARKS).map(({ from, to, kind, insert }) => {
    const { message, fix: name } = wordsFor(kind, state.sliceDoc(from, from + 1));
    const fix: Action = {
      name,
      apply: (view, start, end) =>
        view.dispatch({ changes: { from: start, to: end, insert }, userEvent: 'input.fix' }),
    };
    return { from, to, severity: 'error', message, actions: flaws.length > 1 ? [fix, all] : [fix] };
  });
}

export const jsonLint = linter(diagnose, { delay: 400 });
