import { type Extension, StateEffect, StateField } from '@codemirror/state';
import {
  type EditorView,
  showTooltip,
  type Tooltip,
  ViewPlugin,
  type ViewUpdate,
} from '@codemirror/view';
import styles from './SelectionBar.module.css';
import {
  isWorthy,
  keepSelected,
  runTextAction,
  SETTLE,
  type Selected,
  textActions,
} from './textActions';

const show = StateEffect.define<Tooltip>();

const shown = StateField.define<Tooltip | null>({
  create: () => null,
  update(tooltip, change) {
    for (const effect of change.effects) if (effect.is(show)) return effect.value;
    return change.docChanged || change.selection ? null : tooltip;
  },
  provide: (field) => showTooltip.from(field),
});

const watch = ViewPlugin.fromClass(
  class {
    timer: ReturnType<typeof setTimeout> | undefined;
    update({ view, state, selectionSet, docChanged }: ViewUpdate) {
      if (!selectionSet && !docChanged) return;
      clearTimeout(this.timer);
      const { main, ranges } = state.selection;
      const text = ranges.length === 1 ? state.sliceDoc(main.from, main.to) : '';
      const selected: Selected | null = isWorthy(text)
        ? { text, replace: (insert) => replace(view, main.from, text, insert) }
        : null;
      keepSelected(selected);
      if (!selected) return;
      this.timer = setTimeout(
        () => view.hasFocus && view.dispatch({ effects: show.of(tooltip(main.from, selected)) }),
        SETTLE,
      );
    }
    destroy() {
      clearTimeout(this.timer);
    }
  },
);

/** Nút nổi cạnh đoạn đang bôi chọn trong khung soạn nhiều dòng. */
export const selectionTooltip = (): Extension => (textActions().length ? [shown, watch] : []);

function replace(view: EditorView, from: number, text: string, insert: string): void {
  const to = from + text.length;
  // Khung có thể đã sang nội dung khác trong lúc hộp thoại mở.
  if (!view.dom.isConnected || view.state.sliceDoc(from, to) !== text) return;
  view.dispatch({
    changes: { from, to, insert },
    selection: { anchor: from + insert.length },
    userEvent: 'input.replace',
  });
  view.focus();
}

function tooltip(pos: number, selected: Selected): Tooltip {
  return {
    pos,
    above: true,
    create() {
      const dom = document.createElement('div');
      dom.className = styles.bar ?? '';
      // Giữ con trỏ và đoạn chọn ở lại khung soạn.
      dom.onmousedown = (event) => event.preventDefault();
      for (const action of textActions()) {
        const button = dom.appendChild(document.createElement('button'));
        button.type = 'button';
        button.className = styles.action ?? '';
        button.textContent = action.title();
        button.onclick = () => void runTextAction(action, selected);
      }
      return { dom };
    },
  };
}
