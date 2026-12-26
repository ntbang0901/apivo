import type { CompletionContext, CompletionResult } from '@codemirror/autocomplete';
import type { Extension } from '@codemirror/state';
import {
  Decoration,
  type DecorationSet,
  type EditorView,
  MatchDecorator,
  ViewPlugin,
  type ViewUpdate,
} from '@codemirror/view';
import type { VisibleVariable } from '@/engine/api';
import { originOf } from '@/state/variables';
import type { DynamicVariable } from './dynamic';
import { endOfPlace, pieceAt, shownValue, typingName, variableState } from './template';
import styles from './variables.module.css';

/** Tô màu `{{biến}}` trong khung soạn nhiều dòng. Thẻ của biến tìm chữ này bằng `data-variable`. */
export function variableMarks(variables: VisibleVariable[]): Extension {
  const matcher = new MatchDecorator({
    regexp: /\{\{([^{}\n]*)\}\}/g,
    decoration: ([, name = '']) =>
      Decoration.mark({
        class: `${styles.variable} ${styles[variableState(name, variables)]}`,
        attributes: { 'data-variable': name },
      }),
  });
  return ViewPlugin.fromClass(
    class {
      list: DecorationSet;
      constructor(view: EditorView) {
        this.list = matcher.createDeco(view);
      }
      update(update: ViewUpdate) {
        this.list = matcher.updateDeco(update, this.list);
      }
    },
    { decorations: (plugin) => plugin.list },
  );
}

/** Chữ `{{biến}}` đã tô màu ở con trỏ. */
export function variableAtCaret(view: EditorView): HTMLElement | null {
  const { head } = view.state.selection.main;
  const line = view.state.doc.lineAt(head);
  const piece = pieceAt(line.text, head - line.from);
  if (!piece) return null;
  const { node } = view.domAtPos(line.from + piece.from + 2);
  const element = node instanceof HTMLElement ? node : node.parentElement;
  return element?.closest<HTMLElement>('[data-variable]') ?? null;
}

/** Gợi ý tên biến sau khi gõ `{{`. */
export function variableCompletion(variables: VisibleVariable[], dynamic: DynamicVariable[]) {
  return ({ state, pos }: CompletionContext): CompletionResult | null => {
    const line = state.doc.lineAt(pos);
    const typing = typingName(line.text, pos - line.from);
    if (!typing) return null;
    const to = line.from + endOfPlace(line.text, pos - line.from);
    const wanted = typing.name.toLowerCase();
    const matches = ({ name }: { name: string }) => name.toLowerCase().includes(wanted);
    const known = variables
      .filter((variable) => !variable.shadowed && matches(variable))
      .map((variable) => ({
        label: variable.name,
        detail: shownValue(variable).slice(0, 40),
        info: originOf(variable),
        apply: `{{${variable.name}}}`,
        boost: 1,
      }));
    const built = dynamic.filter(matches).map(({ name, about }) => ({
      label: name,
      detail: about,
      apply: `{{${name}}}`,
    }));
    // Chữ đang gõ gồm cả `{{` còn nhãn thì không, nên phải tự lọc.
    return { from: line.from + typing.from, to, options: [...known, ...built], filter: false };
  };
}
