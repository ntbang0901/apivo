import { ensureSyntaxTree, syntaxTree } from '@codemirror/language';
import { type Diagnostic, linter } from '@codemirror/lint';
import type { EditorState, Extension } from '@codemirror/state';
import type { SyntaxNode } from '@lezer/common';
import type { ScriptPhase } from '@/engine/api';
import { t } from '@/i18n';

const CLOSERS: Record<string, string> = { '(': ')', '[': ']', '{': '}' };

/** Những chỗ script chắc hoặc có thể sẽ hỏng khi chạy. */
export function problemsIn(state: EditorState, phase: ScriptPhase): Diagnostic[] {
  const tree = ensureSyntaxTree(state, state.doc.length, 100) ?? syntaxTree(state);
  const unclosed: Diagnostic[] = [];
  const early: Diagnostic[] = [];
  let other: SyntaxNode | null = null;
  const error = (from: number, to: number, message: string): Diagnostic => ({
    from,
    to,
    severity: 'error',
    message,
  });
  tree.iterate({
    enter: ({ type, from, to, node }) => {
      if (type.isError) other ??= node;
      if (type.name === 'String') {
        const text = state.sliceDoc(from, to);
        if (text.length < 2 || text.at(-1) !== text[0]) {
          // Bộ đọc cho chuỗi hở ăn sang dòng sau.
          const end = Math.min(to, state.doc.lineAt(from).to);
          unclosed.push(error(from, end, t('chuỗi này chưa đóng')));
        }
      }
      const open = node.firstChild;
      const closer = open && CLOSERS[open.name];
      if (closer && node.lastChild?.name !== closer) {
        const message = t('dấu “{bracket}” này chưa được đóng', { bracket: open.name });
        unclosed.push(error(open.from, open.to, message));
      }
      if (phase !== 'beforeRequest' || type.name !== 'MemberExpression') return;
      const object = node.firstChild;
      if (object && state.sliceDoc(object.from, object.to) === 'pm.response') {
        early.push({
          from: object.from,
          to: object.to,
          severity: 'warning',
          message: t('lúc này request chưa được gửi nên chưa có response'),
        });
      }
    },
  });
  // Một lỗi thường kéo theo nhiều chỗ đọc không ra phía sau, nên chỉ gạch chỗ đầu.
  const broken = unclosed.length || !other ? unclosed : [unreadable(state, other, error)];
  return [...broken, ...early].sort((one, two) => one.from - two.from);
}

function unreadable(
  state: EditorState,
  { from, to }: SyntaxNode,
  error: (from: number, to: number, message: string) => Diagnostic,
): Diagnostic {
  // Chỗ thiếu không dài chữ nào thì gạch ký tự đứng trước để còn thấy.
  const start = from === to ? Math.max(0, state.sliceDoc(0, from).trimEnd().length - 1) : from;
  return error(start, Math.max(to, start + 1), t('chỗ này chưa đúng cú pháp JavaScript'));
}

export const scriptLint = (phase: ScriptPhase): Extension =>
  linter((view) => problemsIn(view.state, phase), { delay: 600 });
