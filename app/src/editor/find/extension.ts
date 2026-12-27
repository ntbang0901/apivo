import { search } from '@codemirror/search';
import { EditorState, type Extension } from '@codemirror/state';
import { EditorView, type Panel, type ViewUpdate } from '@codemirror/view';
import { ruler } from './ruler';
import { setZone, zone, zoneMark } from './zone';

/** Một ô tìm đang mở: React vẽ vào `dom`, và được gọi lại mỗi lần khung soạn đổi. */
export interface FindHost {
  view: EditorView;
  dom: HTMLElement;
  subscribe: (listen: (update: ViewUpdate) => void) => () => void;
}

/** Ô tìm và thay nổi ở góc phải khung soạn, thay cho thanh có sẵn của CodeMirror. */
export function finding(onPanel: (host: FindHost | null) => void): Extension {
  const create = (view: EditorView): Panel => {
    const dom = document.createElement('div');
    const listeners = new Set<(update: ViewUpdate) => void>();
    const host: FindHost = {
      view,
      dom,
      subscribe: (listen) => {
        listeners.add(listen);
        return () => listeners.delete(listen);
      },
    };
    return {
      dom,
      top: true,
      mount: () => onPanel(host),
      update: (update) => {
        for (const listen of listeners) listen(update);
      },
      destroy: () => {
        view.plugin(ruler)?.show([], [], -1);
        onPanel(null);
        // Đang giữa lượt cập nhật thì chưa được gửi thay đổi mới.
        queueMicrotask(() => {
          if (view.dom.isConnected && view.state.field(zone, false)) {
            view.dispatch({ effects: setZone.of(null) });
          }
        });
      },
    };
  };
  return [
    search({
      top: true,
      literal: true,
      createPanel: create,
      // Chỗ khớp phải lộ ra dưới ô tìm, không nằm khuất sau nó.
      scrollToMatch: (range) => EditorView.scrollIntoView(range, { y: 'nearest', yMargin: 72 }),
    }),
    zone,
    zoneMark,
    ruler,
    EditorState.allowMultipleSelections.of(true),
  ];
}
