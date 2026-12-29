/**
 * Scroll position of a text pane, remembered for when it is removed while hidden: WebKit reports 0 for a pane
 * that is not shown.
 */
import type { StateEffect } from '@codemirror/state';
import { EditorView } from '@codemirror/view';

export function lastScroll(start?: StateEffect<unknown>) {
  let last = start;
  return {
    extension: EditorView.domEventHandlers({
      scroll(_, view) {
        if (view.scrollDOM.clientHeight) last = view.scrollSnapshot();
      },
    }),
    of: (view: EditorView): StateEffect<unknown> =>
      view.scrollDOM.clientHeight || !last ? view.scrollSnapshot() : last,
  };
}
