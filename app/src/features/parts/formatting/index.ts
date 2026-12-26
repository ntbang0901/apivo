import { isolateHistory } from '@codemirror/commands';
import { ensureSyntaxTree, syntaxTree } from '@codemirror/language';
import { EditorSelection, type EditorState, type TransactionSpec } from '@codemirror/state';
import { EditorView } from '@codemirror/view';
import type { SyntaxNode } from '@lezer/common';
import { type RefObject, useEffect } from 'react';
import { indentOf } from '@/editor/indent';
import { EngineError, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { useSettings } from '@/state/settings';
import { activeItem } from '@/state/tabs';
import { toast } from '@/ui/toast';
import { layoutChanges } from './layout';
import { type FormatKind, pretty, prettyPart } from './pretty';

export type { FormatKind } from './pretty';

interface Composer {
  item: string;
  view: RefObject<EditorView | null>;
  kind: FormatKind;
}

/** Những khung soạn đang nằm trên màn hình. */
const composers = new Set<Composer>();

/** Cho phép làm đẹp khung soạn này. `null` là loại nội dung chưa biết cách làm. */
export function useFormatting(
  item: string,
  view: RefObject<EditorView | null>,
  kind: FormatKind | null,
): void {
  useEffect(() => {
    if (!kind) return;
    const composer = { item, view, kind };
    composers.add(composer);
    return () => void composers.delete(composer);
  }, [item, view, kind]);
}

/** Khung được chỉ tới, không thì khung đang có con trỏ, không thì khung đầu tiên có chữ. */
function composerOf(
  item: string | null,
  wanted?: RefObject<EditorView | null>,
): { view: EditorView; kind: FormatKind } | undefined {
  const own = [...composers].flatMap(({ item: owner, view: { current: view }, kind }) =>
    owner === item && view ? [{ view, kind }] : [],
  );
  if (wanted) return own.find(({ view }) => view === wanted.current);
  return (
    own.find(({ view }) => view.hasFocus) ??
    own.find(({ view }) => view.state.doc.toString().trim()) ??
    own[0]
  );
}

export const canFormat = (): boolean =>
  Boolean(composerOf(activeItem())?.view.state.doc.toString().trim());

/** Làm đẹp phần đang chọn, không chọn gì thì cả khung. Sai cú pháp thì đưa con trỏ tới chỗ sai. */
export async function format(
  item = activeItem(),
  wanted?: RefObject<EditorView | null>,
): Promise<void> {
  const composer = composerOf(item, wanted);
  if (!composer) return;
  const { view, kind } = composer;
  const { state } = view;
  const part = chosenPart(state);
  if (!part.isWhole && cutsLiteral(state, part)) {
    toast(t('Phần đang chọn nằm trong một chuỗi hoặc ghi chú, nên chữ được giữ nguyên'));
    return;
  }
  const text = state.sliceDoc(part.from, part.to);
  const indent = indentOf(useSettings.getState().editor);
  let next: string;
  try {
    next = part.isWhole
      ? await pretty(text, kind, indent)
      : indented(await prettyPart(text, kind, indent), state, part.from);
  } catch (error) {
    toast(part.isWhole ? t('Chưa làm đẹp được') : t('Chưa làm đẹp được phần đang chọn'), {
      kind: 'error',
      description: errorMessage(error),
    });
    if (part.isWhole) showProblem(view, error);
    return;
  }
  // Người dùng đã gõ tiếp trong lúc đợi.
  if (view.state.doc !== state.doc) return;
  if (next === text) {
    toast(t('Phần này đã gọn sẵn'));
    return;
  }
  view.dispatch(replacement(part, text, next));
}

function chosenPart(state: EditorState): { from: number; to: number; isWhole: boolean } {
  const { from, to } = state.selection.main;
  const text = state.sliceDoc(from, to);
  if (!text.trim()) return { from: 0, to: state.doc.length, isWhole: true };
  const start = from + text.length - text.trimStart().length;
  return { from: start, to: start + text.trim().length, isWhole: false };
}

/** Khoảng trắng bên trong những thứ này là nội dung chứ không phải cách trình bày. */
const LITERAL = /String(Value)?$|Comment$|^(RegExp|PropertyName|AttributeValue|Cdata)$/;

/** Đầu hay cuối vùng chọn cắt ngang một chuỗi thì phần còn lại đọc ra nghĩa khác hẳn. */
function cutsLiteral(state: EditorState, { from, to }: { from: number; to: number }): boolean {
  const tree = ensureSyntaxTree(state, to, 500) ?? syntaxTree(state);
  return [from, to].some((at) => {
    for (let node: SyntaxNode | null = tree.resolveInner(at); node; node = node.parent) {
      // Bên trong `${…}` của chuỗi mẫu lại là code.
      if (node.name === 'Interpolation') return false;
      const isCut = node.from < at && at < node.to;
      if (isCut && LITERAL.test(node.name)) return /\s/.test(state.sliceDoc(node.from, node.to));
    }
    return false;
  });
}

/** Các dòng sau thụt vào theo dòng chứa đầu phần được chọn. */
function indented(text: string, state: EditorState, from: number): string {
  const [base] = /^\s*/.exec(state.doc.lineAt(from).text) ?? [''];
  return text.replace(/\n(?!\n|$)/g, `\n${base}`);
}

function replacement(
  { from, to, isWhole }: ReturnType<typeof chosenPart>,
  text: string,
  next: string,
): TransactionSpec {
  const changes = layoutChanges(text, next)?.map((change) => ({
    from: from + change.from,
    to: from + change.to,
    insert: change.insert,
  }));
  return {
    changes: changes ?? { from, to, insert: next },
    ...(isWhole ? {} : { selection: EditorSelection.range(from, from + next.length) }),
    userEvent: 'input.format',
    annotations: isolateHistory.of('full'),
    scrollIntoView: true,
  };
}

function showProblem(view: EditorView, error: unknown): void {
  if (!(error instanceof EngineError)) return;
  const { line, column } = (error.detail ?? {}) as { line?: number; column?: number };
  if (!line || !column || line > view.state.doc.lines) return;
  const { from, text } = view.state.doc.line(line);
  // Phần ruột đếm theo ký tự, còn khung soạn đếm theo đơn vị UTF-16.
  const anchor = from + [...text].slice(0, column - 1).join('').length;
  view.dispatch({
    selection: { anchor },
    effects: EditorView.scrollIntoView(anchor, { y: 'center' }),
  });
  view.focus();
}
