import { type Action, type Diagnostic, linter } from '@codemirror/lint';
import type { EditorView } from '@codemirror/view';
import { t } from '@/i18n';

interface Flaw {
  from: number;
  to: number;
  kind: 'quote' | 'comma';
  insert: string;
}

/** Chuỗi, ghi chú và `{{biến}}` được bỏ qua; bên trong chúng không có gì là hỏng. */
const TOKEN =
  /"(?:[^"\\\n]|\\.)*"?|\/\/[^\n]*|\/\*[\s\S]*?\*\/|\{\{[^{}"\n]*\}\}|[“”„‟]([^“”„‟\n]*)[“”„‟]?|,/g;
const CLOSING = /^(?:\s|\/\/[^\n]*|\/\*[\s\S]*?\*\/)*[}\]]/;

/** Hai lỗi hay gặp khi chép JSON từ chat hay từ code: ngoặc kép cong và dấu phẩy thừa. */
export function findFlaws(text: string): Flaw[] {
  const flaws: Flaw[] = [];
  for (const { 0: token, 1: inside, index: from } of text.matchAll(TOKEN)) {
    const to = from + token.length;
    if (inside !== undefined) {
      const isClosed = token.length > inside.length + 1;
      const insert = isClosed ? JSON.stringify(inside) : `"${inside}`;
      flaws.push({ from, to, kind: 'quote', insert });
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

function diagnose({ state }: EditorView): Diagnostic[] {
  if (state.doc.length > MOST) return [];
  const flaws = findFlaws(state.doc.toString());
  const fixAll: Action = {
    name: t('Sửa cả {count} chỗ', { count: flaws.length }),
    apply: (view) =>
      view.dispatch({ changes: findFlaws(view.state.doc.toString()), userEvent: 'input.fix' }),
  };
  return flaws.slice(0, MOST_MARKS).map(({ from, to, kind, insert }) => {
    const fix: Action = {
      name: kind === 'quote' ? t('Đổi thành ngoặc thẳng') : t('Bỏ dấu phẩy này'),
      apply: (view, start, end) =>
        view.dispatch({ changes: { from: start, to: end, insert }, userEvent: 'input.fix' }),
    };
    return {
      from,
      to,
      severity: 'error',
      message:
        kind === 'quote'
          ? t('JSON chỉ nhận ngoặc kép thẳng, đây là ngoặc cong.')
          : t('Dấu phẩy thừa, ngay sau nó là dấu đóng ngoặc.'),
      actions: flaws.length > 1 ? [fix, fixAll] : [fix],
    };
  });
}

export const jsonLint = linter(diagnose, { delay: 400 });
