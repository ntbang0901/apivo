import { forceParsing, language } from '@codemirror/language';
import { ViewPlugin, type ViewUpdate } from '@codemirror/view';

/** A syntax tree for longer text costs more memory than it is worth. */
const MOST = 5_000_000;
/** Each parse slice is shorter than a frame, then yields to scrolling and typing. */
const SLICE = 10;
const REST = 30;

/**
 * Parses the whole body while idle. CodeMirror only parses around what is shown, so jumping far to a match
 * shows blank text before colors.
 */
export const parseAhead = ViewPlugin.define((view) => {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const plan = () => {
    clearTimeout(timer);
    timer = setTimeout(() => {
      const { doc } = view.state;
      if (!view.state.facet(language) || doc.length > MOST) return;
      if (!forceParsing(view, doc.length, SLICE)) plan();
    }, REST);
  };
  plan();
  return {
    update({ docChanged, startState, state }: ViewUpdate) {
      if (docChanged || startState.facet(language) !== state.facet(language)) plan();
    },
    destroy: () => clearTimeout(timer),
  };
});
