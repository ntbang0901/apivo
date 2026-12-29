import { type EditorState, type Extension, Prec, StateEffect, StateField } from '@codemirror/state';
import { hoverTooltip, keymap, showTooltip, type Tooltip } from '@codemirror/view';
import { clsx } from 'clsx';
import { callAt, calledName, known, textOf, treeOf } from './functions';
import styles from './jsdoc.module.css';
import { describeFunction } from './view';

const boxed = (dom: HTMLElement, more?: string) => {
  const box = document.createElement('div');
  box.className = clsx(styles.tooltip, more);
  box.append(dom);
  return { dom: box };
};

const onName = hoverTooltip((view, pos, side) => {
  const node = treeOf(view.state).resolveInner(pos, side);
  const target = node.name === 'PropertyName' ? node.parent : node;
  if (!target || (node.name !== 'VariableName' && node.name !== 'PropertyName')) return null;
  const name = calledName(target, textOf(view.state));
  const found = name ? known(view.state).find((one) => one.name === name) : undefined;
  if (!found) return null;
  return {
    pos: node.from,
    end: node.to,
    above: true,
    create: () => boxed(describeFunction(found)),
  };
});

function signatureOf(state: EditorState): Tooltip | null {
  const { main } = state.selection;
  if (!main.empty) return null;
  const call = callAt(state, main.head);
  const found = call && known(state).find((one) => one.name === call.name);
  if (!call || !found) return null;
  return {
    pos: call.open,
    above: true,
    create: () => boxed(describeFunction(found, call.index), styles.signatureTooltip),
  };
}

const dismiss = StateEffect.define<null>();

/** The parameter hint while typing inside a call's parentheses. Esc closes it. */
const whileTyping = StateField.define<Tooltip | null>({
  create: () => null,
  update(old, transaction) {
    if (transaction.effects.some((effect) => effect.is(dismiss))) return null;
    if (!transaction.docChanged && !transaction.selection) return old;
    return signatureOf(transaction.state);
  },
  provide: (field) => showTooltip.from(field),
});

const closeKey = keymap.of([
  {
    key: 'Escape',
    run: (view) => {
      if (!view.state.field(whileTyping)) return false;
      view.dispatch({ effects: dismiss.of(null) });
      return true;
    },
  },
]);

/** JSDoc documentation on hovering a function name and while typing arguments. */
export const jsdocTooltips: Extension = [onName, whileTyping, Prec.high(closeKey)];
