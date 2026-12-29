import { search } from '@codemirror/search';
import { EditorState, type Extension } from '@codemirror/state';
import { EditorView, type Panel, type ViewUpdate } from '@codemirror/view';
import { ruler } from './ruler';
import { setZone, zone, zoneMark } from './zone';

/** An open find box: React draws into `dom` and is called again whenever the editor changes. */
export interface FindHost {
  view: EditorView;
  dom: HTMLElement;
  subscribe: (listen: (update: ViewUpdate) => void) => () => void;
}

/** A floating find and replace box at the editor's right corner, instead of CodeMirror's own bar. */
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
        // A new change cannot be dispatched in the middle of an update.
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
      // A match must show below the find box, not hide behind it.
      scrollToMatch: (range) => EditorView.scrollIntoView(range, { y: 'nearest', yMargin: 72 }),
    }),
    zone,
    zoneMark,
    ruler,
    EditorState.allowMultipleSelections.of(true),
  ];
}
