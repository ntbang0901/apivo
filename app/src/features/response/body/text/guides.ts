import type { Text } from '@codemirror/state';
import {
  Decoration,
  type DecorationSet,
  type EditorView,
  ViewPlugin,
  type ViewUpdate,
} from '@codemirror/view';

/** A few first lines are enough to tell how many columns each level indents. */
const LOOKED = 50;
/** Deeper than this the rules are just a block of color. */
const DEEPEST = 40;

const leading = (line: string) => line.length - line.trimStart().length;

function indentUnit(doc: Text): number {
  for (let number = 1; number <= Math.min(doc.lines, LOOKED); number++) {
    const spaces = leading(doc.line(number).text);
    if (spaces) return spaces;
  }
  return 0;
}

function paint(view: EditorView): DecorationSet {
  const unit = indentUnit(view.state.doc);
  if (!unit) return Decoration.none;
  const lines = [];
  for (const { from, to } of view.visibleRanges) {
    for (let at = from; at <= to; ) {
      const line = view.state.doc.lineAt(at);
      const depth = Math.min(DEEPEST, Math.floor(leading(line.text) / unit));
      if (depth) {
        const style = `--depth:${depth};--unit:${unit}`;
        lines.push(Decoration.line({ attributes: { class: 'cm-guides', style } }).range(line.from));
      }
      at = line.to + 1;
    }
  }
  return Decoration.set(lines, true);
}

/** A vertical rule at each indent level, drawn only for visible lines. */
export const indentGuides = ViewPlugin.define(
  (view) => ({
    guides: paint(view),
    update(update: ViewUpdate) {
      if (update.docChanged || update.viewportChanged) this.guides = paint(update.view);
    },
  }),
  { decorations: (plugin) => plugin.guides },
);
