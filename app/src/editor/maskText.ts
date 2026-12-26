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

/** Che chữ trong khung soạn mã như ô mật khẩu, trừ tên các `{{biến}}`. */
export const maskText = ViewPlugin.define(
  (view) => ({
    covered: cover(view),
    update(update: ViewUpdate) {
      if (update.docChanged) this.covered = cover(update.view);
    },
  }),
  { decorations: ({ covered }) => covered },
);
