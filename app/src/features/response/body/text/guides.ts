import type { Text } from '@codemirror/state';
import {
  Decoration,
  type DecorationSet,
  type EditorView,
  ViewPlugin,
  type ViewUpdate,
} from '@codemirror/view';

/** Chỉ cần vài dòng đầu là biết chữ thụt mỗi cấp mấy ô. */
const LOOKED = 50;
/** Sâu hơn thế này thì vạch chỉ còn là một mảng màu. */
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

/** Vạch dọc ở mỗi cấp thụt vào, chỉ vẽ cho những dòng đang thấy. */
export const indentGuides = ViewPlugin.define(
  (view) => ({
    guides: paint(view),
    update(update: ViewUpdate) {
      if (update.docChanged || update.viewportChanged) this.guides = paint(update.view);
    },
  }),
  { decorations: (plugin) => plugin.guides },
);
