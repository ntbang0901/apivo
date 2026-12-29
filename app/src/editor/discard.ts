import { EditorState } from '@codemirror/state';
import type { EditorView } from '@codemirror/view';

/**
 * Removes a text pane for good. WebKit sometimes holds on to an element taken off the page until the user
 * opens another tab, and that element drags the whole pane along, so the text has to be taken out first.
 */
export function discard(view: EditorView): void {
  view.setState(EditorState.create());
  view.destroy();
}
