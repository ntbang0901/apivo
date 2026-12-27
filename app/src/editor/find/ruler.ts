import { forEachDiagnostic } from '@codemirror/lint';
import { EditorView, ViewPlugin } from '@codemirror/view';
import type { Hit } from './matches';

/** Dải vạch ở mép phải: chỗ khớp và chỗ sai nằm đâu trong cả văn bản, bấm vào là tới. */
export const ruler = ViewPlugin.define((view) => {
  const dom = document.createElement('div');
  dom.className = 'cm-ruler';
  dom.setAttribute('aria-hidden', 'true');
  view.dom.append(dom);
  let list: Hit[] = [];
  let current = -1;
  let later = 0;
  type Mark = [top: number, kind: 'hit' | 'now' | 'wrong', at: number];
  const read = (): Mark[] => {
    const room = view.scrollDOM.clientHeight;
    const scale = Math.min(1, room / view.contentHeight);
    const top = (at: number) => {
      const block = view.lineBlockAt(Math.min(at, view.state.doc.length));
      return Math.round(Math.min(room - 4, (block.top + block.height / 2) * scale - 1));
    };
    const marks = new Map<number, Mark>();
    const { length } = view.state.doc;
    for (const { from } of list) {
      if (from > length) break;
      const y = top(from);
      if (!marks.has(y)) marks.set(y, [y, 'hit', from]);
    }
    const now = list[current];
    if (now) marks.set(top(now.from), [top(now.from), 'now', now.from]);
    const wrong: Mark[] = [];
    forEachDiagnostic(view.state, (_, from) => wrong.push([top(from), 'wrong', from]));
    return [...marks.values(), ...wrong];
  };
  const write = (marks: Mark[]) =>
    dom.replaceChildren(
      ...marks.map(([top, kind, at]) => {
        const mark = document.createElement('i');
        mark.dataset.kind = kind;
        mark.style.top = `${top}px`;
        mark.dataset.at = String(at);
        return mark;
      }),
    );
  const draw = () => view.requestMeasure({ key: dom, read, write });
  dom.addEventListener('mousedown', (event) => {
    const mark = event.target as HTMLElement;
    if (!mark.dataset.at) return;
    event.preventDefault();
    const at = Number(mark.dataset.at);
    const hit = mark.dataset.kind === 'wrong' ? undefined : list.find((one) => one.from === at);
    view.dispatch({
      selection: hit ? { anchor: hit.from, head: hit.to } : { anchor: at },
      effects: EditorView.scrollIntoView(at, { y: 'center' }),
      userEvent: 'select.search',
    });
  });
  draw();
  return {
    show(next: Hit[], at: number) {
      list = next;
      current = at;
      draw();
    },
    update(update) {
      const effects = update.transactions.some((one) => one.effects.length > 0);
      if (!update.docChanged && !update.geometryChanged && !effects) return;
      // Đang gõ thì vạch đứng yên, ngừng tay mới vẽ lại.
      clearTimeout(later);
      if (update.docChanged) later = window.setTimeout(draw, 150);
      else draw();
    },
    destroy: () => {
      clearTimeout(later);
      dom.remove();
    },
  };
});
