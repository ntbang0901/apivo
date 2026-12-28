/**
 * Chỗ cuộn của một khung chữ, để còn nhớ khi khung bị gỡ lúc đang khuất: khung không hiện thì WebKit trả
 * chỗ cuộn là 0.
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
