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
import type { DynamicVariable, VariableFunction } from './dynamic';
import { type Suggestion, suggestionsAt } from './suggest';
import { pieceAt, variableState } from './template';
import { variableTools } from './tools';
import styles from './variables.module.css';

/** Colors `{{variables}}` in multiline editors. The variable card finds this text by `data-variable`. */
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

/** The colored `{{variable}}` text at the cursor. */
export function variableAtCaret(view: EditorView): HTMLElement | null {
  const { head } = view.state.selection.main;
  const line = view.state.doc.lineAt(head);
  const piece = pieceAt(line.text, head - line.from);
  if (!piece) return null;
  const { node } = view.domAtPos(line.from + piece.from + 2);
  const element = node instanceof HTMLElement ? node : node.parentElement;
  return element?.closest<HTMLElement>('[data-variable]') ?? null;
}

/** Suggests variable names after `{{`, and function names after `|`. */
export function variableCompletion(
  variables: VisibleVariable[],
  dynamic: DynamicVariable[],
  functions: VariableFunction[],
) {
  return ({ state, pos }: CompletionContext): CompletionResult | null => {
    const line = state.doc.lineAt(pos);
    const found = suggestionsAt(line.text, pos - line.from, { variables, dynamic, functions });
    const [first] = found;
    if (!first) return null;
    const options = found.map((one) => ({
      label: one.label,
      apply: (view: EditorView) => void apply(view, line.from, one),
      ...(one.detail === undefined ? {} : { detail: one.detail.slice(0, 60) }),
      ...(one.origin === undefined ? {} : { info: one.origin }),
    }));
    // The typed text includes `{{` but labels do not, so the list is prefiltered.
    return { from: line.from + first.from, to: line.from + first.to, options, filter: false };
  };
}

async function apply(view: EditorView, start: number, one: Suggestion): Promise<void> {
  const insert = one.picker ? await variableTools().pickResponse?.() : one.text;
  if (!insert) return;
  const from = start + one.from;
  const [anchor, head] = one.select ?? [insert.length, insert.length];
  view.dispatch({
    changes: { from, to: start + one.to, insert },
    selection: { anchor: from + anchor, head: from + head },
    userEvent: 'input.complete',
    scrollIntoView: true,
  });
  view.focus();
}
