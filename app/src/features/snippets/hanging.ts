import {
  Decoration,
  type DecorationSet,
  type EditorView,
  ViewPlugin,
  type ViewUpdate,
} from '@codemirror/view';

const HUNG = Decoration.line({ class: 'cm-hung' });

function draw(view: EditorView): DecorationSet {
  const lines = [];
  for (const { from, to } of view.visibleRanges) {
    for (let at = from; at <= to; ) {
      const line = view.state.doc.lineAt(at);
      lines.push(HUNG.range(line.from));
      at = line.to + 1;
    }
  }
  return Decoration.set(lines);
}

/** A wrapped long line is indented, so it is visibly still one line of code. */
export const hanging = ViewPlugin.fromClass(
  class {
    list: DecorationSet;
    constructor(view: EditorView) {
      this.list = draw(view);
    }
    update(update: ViewUpdate) {
      if (update.docChanged || update.viewportChanged) this.list = draw(update.view);
    }
  },
  { decorations: (plugin) => plugin.list },
);
