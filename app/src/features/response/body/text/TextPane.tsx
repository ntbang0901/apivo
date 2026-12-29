import { foldEffect, foldState } from '@codemirror/language';
import { EditorState, type StateEffect } from '@codemirror/state';
import { type DecorationSet, EditorView } from '@codemirror/view';
import { type Ref, useImperativeHandle, useLayoutEffect, useRef } from 'react';
import { discard } from '@/editor/discard';
import { type CodeLanguage, loadLanguage, readyLanguage } from '@/editor/languages';
import { lastScroll } from '@/editor/lastScroll';
import { t } from '@/i18n';
import { useSettings } from '@/state/settings';
import { toastError } from '@/ui/toast';
import type { BodyText } from '../bodyText';
import { useCodeLook } from './codeLook';
import styles from './TextPane.module.css';
import {
  callbacks,
  language,
  linkAt,
  markup,
  preferences,
  reading,
  viewerExtensions,
} from './viewer';

/** A place in the text: line from 1, column is the number of characters before. */
export interface Place {
  line: number;
  column: number;
}

interface Props {
  label: string;
  text: BodyText;
  /** Shows only this many first parts. */
  shown: number;
  language: CodeLanguage;
  wrap: boolean;
  onPlace: (place: Place) => void;
  onLink: (url: string) => void;
  /** The parts needed are poured in. */
  onReady: () => void;
  ref: Ref<EditorView | null>;
}

/**
 * Only the reading place is remembered. The text is fetched again from `BodyText`, so no copy outlives the
 * body.
 */
interface Saved {
  poured: number;
  /**
   * The selection, or just the cursor. `null` while nobody has placed a cursor, so a rebuild does not open
   * the path at the foot of the body on its own.
   */
  selection: { anchor: number; head: number } | null;
  folds: ReturnType<EditorState['field']>;
  scroll: StateEffect<unknown>;
}

/** The reading place, so switching section and back does not start over. */
const saved = new Map<string, Saved>();
const KEPT = 50;
/**
 * Text shorter than this is rebuilt in one go. Doing that with longer text freezes the interface for a
 * moment.
 */
const AT_ONCE = 12 * 1024 * 1024;

/** Parts shown when the pane was left, 0 while this text has never been read. */
export const pouredOf = (key: string): number => saved.get(key)?.poured ?? 0;

const nextFrame = () => new Promise((done) => requestAnimationFrame(done));

/** The body text, poured in part by part so the interface does not stop. Each `text` needs its own `key`. */
export function TextPane(props: Props) {
  const { label, text, shown, language: name, wrap, ref } = props;
  const box = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView | null>(null);
  const poured = useRef(0);
  /** A cursor has been placed in the text. */
  const isPlaced = useRef(false);
  /** The remembered reading place, waiting for enough text to arrive before it can be restored. */
  const pending = useRef<Saved | null>(null);
  const latest = useRef(props);
  latest.current = props;
  const lineNumbers = useSettings((state) => state.editor.lineNumbers);
  const look = useCodeLook();

  // biome-ignore lint/correctness/useExhaustiveDependencies: built once per `text`
  useLayoutEffect(() => {
    if (!box.current) return;
    const old = saved.get(text.key);
    // While the text is still in memory a rebuilt pane has everything at once, with no blank flash.
    const whole = old && text.length <= AT_ONCE ? textAt(text, old.poured) : null;
    const back = whole === null ? null : (old ?? null);
    // Text that must be read again but is short enough is shown only when complete, so the top of the body is
    // not seen before the old place.
    const isHeld = old && whole === null && text.length <= AT_ONCE;
    const first = whole ?? (text.parts && !isHeld ? text.part(0) : '');
    poured.current = back?.poured ?? (typeof first === 'string' && text.parts && !isHeld ? 1 : 0);
    pending.current = back ? null : (old ?? null);
    const scrolled = lastScroll(old?.scroll);
    const extensions = [
      scrolled.extension,
      // Turning wrapping on after building makes a line of several MB lay out again from scratch.
      viewerExtensions(label, reading(wrap, lineNumbers)),
      back ? foldState.init(() => back.folds as never) : [],
    ];
    const state = EditorState.create({
      doc: typeof first === 'string' ? first : '',
      ...(back?.selection ? { selection: back.selection } : {}),
      extensions,
    });
    const next = new EditorView({
      parent: box.current,
      state,
      ...(back ? { scrollTo: back.scroll } : {}),
    });
    next.dispatch({ effects: callbacks.reconfigure(listeners(latest, isPlaced)) });
    // Puts the old cursor back only so that listeners know where it is.
    if (back?.selection) next.dispatch({ selection: next.state.selection });
    if (back) settleNow(next);
    view.current = next;
    return () => {
      // A place not yet restored means the current one is not worth remembering.
      if (!pending.current) {
        const { anchor, head } = next.state.selection.main;
        keep(text.key, {
          poured: poured.current,
          selection: isPlaced.current ? { anchor, head } : null,
          folds: next.state.field(foldState, false),
          scroll: scrolled.of(next),
        });
      }
      discard(next);
      view.current = null;
    };
  }, []);

  useImperativeHandle(ref, () => view.current as EditorView, []);

  useLayoutEffect(() => {
    let stale = false;
    const settle = () => {
      const old = pending.current;
      if (!old || !view.current || poured.current < old.poured) return;
      pending.current = null;
      if (!isTouched(view.current)) goBack(view.current, old);
    };
    const pour = async () => {
      settle();
      const old = pending.current;
      if (old && !poured.current && text.length <= AT_ONCE) {
        const all = await Promise.all(Array.from({ length: old.poured }, (_, at) => text.part(at)));
        if (stale || !view.current) return;
        view.current.dispatch({ changes: { from: 0, insert: all.join('') } });
        poured.current = old.poured;
        settle();
      }
      while (poured.current < Math.min(shown, text.parts)) {
        const part = await text.part(poured.current);
        const now = view.current;
        if (stale || !now) return;
        now.dispatch({ changes: { from: now.state.doc.length, insert: part } });
        poured.current++;
        settle();
        await nextFrame();
      }
      if (!stale) latest.current.onReady();
    };
    pour().catch((error) => toastError(t("Couldn't read the whole body"), error));
    return () => {
      stale = true;
    };
  }, [text, shown]);

  const isFirst = useRef(true);
  useLayoutEffect(() => {
    if (isFirst.current) {
      isFirst.current = false;
      return;
    }
    view.current?.dispatch({ effects: preferences.reconfigure(reading(wrap, lineNumbers)) });
  }, [wrap, lineNumbers]);

  useLayoutEffect(() => {
    let stale = false;
    const isMarkup = name === 'html' || name === 'xml';
    const apply = (found: ReturnType<typeof readyLanguage>) =>
      !stale &&
      view.current?.dispatch({
        effects: language.reconfigure([found ?? [], markup.of(isMarkup)]),
      });
    const ready = readyLanguage(name);
    if (ready) apply(ready);
    else void loadLanguage(name).then(apply);
    return () => {
      stale = true;
    };
  }, [name]);

  return (
    <section
      ref={box}
      aria-label={label}
      className={styles.pane}
      style={look}
      // The outline around the pane is only for keyboard users to know where they are.
      onPointerDown={({ currentTarget }) => {
        currentTarget.dataset.pointed = '';
      }}
      onBlur={({ currentTarget, relatedTarget }) => {
        if (!currentTarget.contains(relatedTarget)) delete currentTarget.dataset.pointed;
      }}
    />
  );
}

function listeners(latest: { current: Props }, isPlaced: { current: boolean }) {
  return [
    EditorView.updateListener.of(({ selectionSet, state }) => {
      if (!selectionSet) return;
      isPlaced.current = true;
      const { head } = state.selection.main;
      const line = state.doc.lineAt(head);
      latest.current.onPlace({ line: line.number, column: head - line.from });
    }),
    EditorView.domEventHandlers({
      mousedown(event, view) {
        if (event.button !== 0 || !(event.metaKey || event.ctrlKey)) return false;
        const at = view.posAtCoords(event);
        const link = at === null ? undefined : linkAt(view, at);
        if (!link) return false;
        event.preventDefault();
        latest.current.onLink(link.url);
        return true;
      },
    }),
  ];
}

/** The text of the first `count` parts, `null` when some have to be read again. */
function textAt(text: BodyText, count: number): string | null {
  const parts: string[] = [];
  for (let index = 0; index < count; index++) {
    const part = text.part(index);
    if (typeof part !== 'string') {
      // The read has started; the step that pours the text reports its failure.
      part.catch(() => {});
      return null;
    }
    parts.push(part);
  }
  return parts.join('');
}

/**
 * If the user scrolled or placed the cursor while the text was still arriving, do not pull them elsewhere.
 */
const isTouched = ({ scrollDOM, state }: EditorView): boolean =>
  scrollDOM.scrollTop > 0 || !state.selection.main.empty || state.selection.main.head > 0;

function goBack(view: EditorView, { selection, folds, scroll }: Saved): void {
  const found: StateEffect<unknown>[] = [scroll];
  (folds as DecorationSet | undefined)?.between(0, view.state.doc.length, (from, to) => {
    found.push(foldEffect.of({ from, to }));
  });
  view.dispatch({ ...(selection ? { selection } : {}), effects: found });
  settleNow(view);
}

/**
 * Asking for a position makes the editor measure and scroll at once, instead of jumping to the old place a
 * frame later.
 */
const settleNow = (view: EditorView) => void view.elementAtHeight(0);

function keep(key: string, place: Saved): void {
  saved.delete(key);
  saved.set(key, place);
  const [oldest] = saved.keys();
  if (saved.size > KEPT && oldest !== undefined) saved.delete(oldest);
}
