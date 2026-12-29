import { EditorState } from '@codemirror/state';
import type { EditorView } from '@codemirror/view';

/**
 * Gỡ hẳn một khung chữ. Có lúc WebKit còn giữ phần tử đã gỡ khỏi trang tới khi người dùng mở tab khác, và
 * phần tử đó kéo theo cả khung, nên phải lấy chữ ra trước.
 */
export function discard(view: EditorView): void {
  view.setState(EditorState.create());
  view.destroy();
}
