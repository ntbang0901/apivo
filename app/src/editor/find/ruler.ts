import { forEachDiagnostic } from '@codemirror/lint';
import { EditorView, ViewPlugin } from '@codemirror/view';

/**
 * With tens of thousands of matches thinner marks are enough: the strip is only about a thousand pixels tall.
 */
const MOST_READ = 4000;

/** A strip of marks on the right edge: where matches and errors are in the whole text; click to go there. */
export const ruler = ViewPlugin.define((view) => {
  const dom = document.createElement('div');
  dom.className = 'cm-ruler';
  dom.setAttribute('aria-hidden', 'true');
  view.dom.append(dom);
  let starts: ArrayLike<number> = [];
  let ends: ArrayLike<number> = [];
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
    const step = Math.max(1, Math.ceil(starts.length / MOST_READ));
    for (let index = 0; index < starts.length; index += step) {
      const from = starts[index] ?? 0;
      if (from > length) break;
      const y = top(from);
      if (!marks.has(y)) marks.set(y, [y, 'hit', from]);
    }
    const now = starts[current];
    if (now !== undefined && now <= length) marks.set(top(now), [top(now), 'now', now]);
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
    const hit = mark.dataset.kind === 'wrong' ? -1 : Array.prototype.indexOf.call(starts, at);
    view.dispatch({
      selection: { anchor: at, head: ends[hit] ?? at },
      effects: EditorView.scrollIntoView(at, { y: 'center' }),
      userEvent: 'select.search',
    });
  });
  draw();
  return {
    show(from: ArrayLike<number>, to: ArrayLike<number>, at: number) {
      starts = from;
      ends = to;
      current = at;
      draw();
    },
    update(update) {
      const effects = update.transactions.some((one) => one.effects.length > 0);
      if (!update.docChanged && !update.geometryChanged && !effects) return;
      // The marks hold still while typing and are redrawn after a pause.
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
