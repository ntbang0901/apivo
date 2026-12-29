import type { Extension } from '@codemirror/state';
import { EditorView, ViewPlugin } from '@codemirror/view';
import { type RefObject, useMemo, useState } from 'react';
import type { Wrong } from '@/editor/json/check';
import { formatNumber, t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { fixAll, flawsIn, jsonLint, whyFlawed, whyWrong, wrongIn } from './jsonFlaws';

interface Found {
  count: number;
  line: number;
  at: number;
  /** What is wrong, when there is a single place. */
  what?: string;
  /** A syntax error, when it is not a pasting mistake. */
  wrong?: Wrong;
}

const DELAY = 400;
const NEAR = 200;

function look(view: EditorView): Found | null {
  const { state, hasFocus } = view;
  const wrong = wrongIn(view);
  if (wrong) {
    const line = state.doc.lineAt(wrong.line ?? wrong.from).number;
    return { count: 1, line, at: wrong.from, what: whyWrong(wrong), wrong };
  }
  const { head } = state.selection.main;
  // A comma just typed before the next item is not extra yet.
  const isTyping = (comma: number) =>
    hasFocus && comma <= head && head < comma + NEAR && !state.sliceDoc(comma, head).trim();
  const flaws = flawsIn(state.doc).filter(({ kind, to }) => kind !== 'comma' || !isTyping(to));
  const [first] = flaws;
  if (!first) return null;
  const line = state.doc.lineAt(first.from).number;
  const what = whyFlawed(first, state.sliceDoc(first.from, first.from + 1));
  return { count: flaws.length, line, at: first.from, ...(flaws.length === 1 && { what }) };
}

const watch = (report: (found: Found | null) => void): Extension =>
  ViewPlugin.define((view) => {
    let timer = 0;
    const later = () => {
      clearTimeout(timer);
      timer = window.setTimeout(() => report(look(view)), DELAY);
    };
    later();
    return {
      update: (update) => {
        if (update.docChanged || update.selectionSet || update.focusChanged) later();
      },
      destroy: () => clearTimeout(timer),
    };
  });

/** The extension added to the JSON editor, and what it just found. */
export function useJsonFlaws(): { extension: Extension; found: Found | null } {
  const [found, setFound] = useState<Found | null>(null);
  const extension = useMemo(() => [jsonLint, watch(setFound)], []);
  return { extension, found };
}

interface Props {
  found: Found | null;
  view: RefObject<EditorView | null>;
}

/** The red underline is only readable by hovering, hence this bar as well. */
export function JsonFlawNote({ found, view }: Props) {
  if (!found) return null;
  const { count, line, at, what, wrong } = found;
  const fix = () => {
    if (wrong?.fix) view.current?.dispatch({ changes: wrong.fix, userEvent: 'input.fix' });
    else if (view.current) fixAll(view.current);
    // The button disappears with the error, so focus returns to the editor.
    view.current?.focus();
  };
  const show = () => {
    view.current?.dispatch({
      selection: { anchor: at },
      effects: EditorView.scrollIntoView(at, { y: 'center' }),
    });
    view.current?.focus();
  };
  return (
    <Banner
      kind="warn"
      actions={
        <>
          <Button size="sm" onClick={show}>
            {t('Go to line {line}', { line: formatNumber(line) })}
          </Button>
          {(!wrong || wrong.fix) && (
            <Button size="sm" onClick={fix}>
              {t('Fix it')}
            </Button>
          )}
        </>
      }
    >
      {what
        ? t('Line {line}: {why}', { line: formatNumber(line), why: what })
        : t(
            'The JSON has {count} {count:problem|problems}: curly quotes, extra commas or unusual spaces.',
            { count },
          )}
    </Banner>
  );
}
