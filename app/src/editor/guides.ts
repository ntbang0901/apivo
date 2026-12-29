import { getIndentUnit } from '@codemirror/language';
import {
  Decoration,
  type DecorationSet,
  type EditorView,
  ViewPlugin,
  type ViewUpdate,
} from '@codemirror/view';

const made = new Map<string, Decoration>();

/** One vertical rule per indent level, drawn as the line's background so it takes no room. */
function guideFor(depth: number, unit: number): Decoration {
  const key = `${depth} ${unit}`;
  let found = made.get(key);
  if (!found) {
    const style = [
      `background-image: repeating-linear-gradient(to right, var(--border) 0 1px, transparent 1px ${unit}ch)`,
      `background-size: ${depth * unit}ch 100%`,
    ].join(';');
    found = Decoration.line({ class: 'cm-guides', attributes: { style } });
    made.set(key, found);
  }
  return found;
}

/** Columns taken by a line's indentation; a tab counts to the next tab stop. */
function widthOf(line: string, tab: number): number {
  let width = 0;
  for (const char of line) {
    if (char === ' ') width += 1;
    else if (char === '\t') width += tab - (width % tab);
    else break;
  }
  return width;
}

function draw(view: EditorView): DecorationSet {
  const { state } = view;
  const unit = getIndentUnit(state);
  const lines = [];
  for (const { from, to } of view.visibleRanges) {
    for (let at = from; at <= to; ) {
      const line = state.doc.lineAt(at);
      const depth = Math.floor(widthOf(line.text.slice(0, 200), state.tabSize) / unit);
      if (depth) lines.push(guideFor(depth, unit).range(line.from));
      at = line.to + 1;
    }
  }
  return Decoration.set(lines);
}

export const indentGuides = ViewPlugin.fromClass(
  class {
    list: DecorationSet;
    constructor(view: EditorView) {
      this.list = draw(view);
    }
    update(update: ViewUpdate) {
      // Changing the indent setting changes the number of rules too.
      const reset = getIndentUnit(update.startState) !== getIndentUnit(update.state);
      if (update.docChanged || update.viewportChanged || reset) this.list = draw(update.view);
    }
  },
  { decorations: (plugin) => plugin.list },
);
