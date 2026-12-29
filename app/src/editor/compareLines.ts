import { type EditorState, type Extension, RangeSetBuilder, StateField } from '@codemirror/state';
import { Decoration, type DecorationSet, EditorView } from '@codemirror/view';

/** First and last line, counted from 1. */
export type LineRange = [first: number, last: number];

const look = Decoration.line({ class: 'cm-skippedLine' });

function mark(state: EditorState, ranges: LineRange[]): DecorationSet {
  const builder = new RangeSetBuilder<Decoration>();
  for (const [first, last] of ranges.toSorted((a, b) => a[0] - b[0])) {
    for (let line = first; line <= Math.min(last, state.doc.lines); line++) {
      const { from } = state.doc.line(line);
      builder.add(from, from, look);
    }
  }
  return builder.finish();
}

/** Dims the lines left out of the comparison. */
export const skipped = (ranges: LineRange[]): Extension =>
  ranges.length
    ? StateField.define({
        create: (state) => mark(state, ranges),
        update: (marks) => marks,
        provide: (field) => EditorView.decorations.from(field),
      })
    : [];
