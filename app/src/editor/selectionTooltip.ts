import { type Extension, StateEffect, StateField } from '@codemirror/state';
import { showTooltip, type Tooltip, ViewPlugin, type ViewUpdate } from '@codemirror/view';
import type { FocusedText } from './focused';
import styles from './SelectionBar.module.css';
import { isWorthy, SETTLE, textActions } from './textActions';

const show = StateEffect.define<Tooltip>();

const shown = StateField.define<Tooltip | null>({
  create: () => null,
  update(tooltip, change) {
    for (const effect of change.effects) if (effect.is(show)) return effect.value;
    return change.docChanged || change.selection ? null : tooltip;
  },
  provide: (field) => showTooltip.from(field),
});

const watch = (read: () => FocusedText | null) =>
  ViewPlugin.fromClass(
    class {
      timer: ReturnType<typeof setTimeout> | undefined;
      update({ view, state, selectionSet, docChanged }: ViewUpdate) {
        if (!selectionSet && !docChanged) return;
        clearTimeout(this.timer);
        const { main, ranges } = state.selection;
        if (ranges.length > 1 || !isWorthy(state.sliceDoc(main.from, main.to))) return;
        this.timer = setTimeout(() => {
          const field = view.hasFocus && read();
          if (field) view.dispatch({ effects: show.of(tooltip(main.from, field)) });
        }, SETTLE);
      }
      destroy() {
        clearTimeout(this.timer);
      }
    },
  );

/** The floating button beside the selection in a multiline editor. */
export const selectionTooltip = (read: () => FocusedText | null): Extension =>
  textActions().length ? [shown, watch(read)] : [];

function tooltip(pos: number, field: FocusedText): Tooltip {
  return {
    pos,
    above: true,
    create() {
      const dom = document.createElement('div');
      dom.className = styles.bar ?? '';
      // Keeps the cursor and selection in the editor.
      dom.onmousedown = (event) => event.preventDefault();
      for (const { title, run } of textActions()) {
        const button = dom.appendChild(document.createElement('button'));
        button.type = 'button';
        button.className = styles.action ?? '';
        button.textContent = title();
        button.onclick = () => void run(field);
      }
      return { dom };
    },
  };
}
