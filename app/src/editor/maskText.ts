import { type Range, RangeSet } from '@codemirror/state';
import { Decoration, type EditorView, ViewPlugin, type ViewUpdate } from '@codemirror/view';
import { splitTemplate } from './template';
import styles from './VariableField.module.css';

const hidden = Decoration.mark({ class: styles.masked ?? '' });

function cover(view: EditorView) {
  const found: Range<Decoration>[] = [];
  for (const { text, from, name } of splitTemplate(view.state.doc.toString())) {
    if (name === undefined) found.push(hidden.range(from, from + text.length));
  }
  return RangeSet.of(found);
}

/** Masks text in a code editor like a password field, except the names of `{{variables}}`. */
export const maskText = ViewPlugin.define(
  (view) => ({
    covered: cover(view),
    update(update: ViewUpdate) {
      if (update.docChanged) this.covered = cover(update.view);
    },
  }),
  { decorations: ({ covered }) => covered },
);
