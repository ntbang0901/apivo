import { EditorSelection } from '@codemirror/state';
import type { EditorView } from '@codemirror/view';
import { type RefObject, useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { Finder } from '@/editor/find/FindBox';
import { remember, useKept } from '@/editor/find/kept';
import { MOST } from '@/editor/find/matches';
import { ruler } from '@/editor/find/ruler';
import { setZone, type Zone, zone } from '@/editor/find/zone';
import { t } from '@/i18n';
import type { BodyText } from '../bodyText';
import { type Found, findAll, nearest, type Query } from './find';
import { Reader, TooSlow } from './reader';
import { matchIn, reveal, setMarks, setOutline } from './viewer';

/** With text this long each search takes hundreds of ms, so fast typing only searches the final text. */
const LONG = 5_000_000;
const TYPING = 100;
/** A line several MB long is only scanned this far before there is a real result. */
const GLANCE = 200_000;

interface Options {
  /** The text pane has all the parts it needs. */
  isReady: boolean;
  open: boolean;
  /** This text was read before, so the reading place and the search term have to be intact. */
  isBack: boolean;
  /** The text is JSON small enough to search field names and values separately. */
  json: boolean;
  onClose: () => void;
}

interface State {
  found: Found | null;
  current: number;
  problem: Finder['problem'];
}

const NOTHING: State = { found: null, current: -1, problem: null };

/** Searches the visible parts and computes their indent outline so they can fold. */
export function useFind(
  view: RefObject<EditorView | null>,
  text: BodyText,
  shown: number,
  { isReady, open, isBack, json, onClose }: Options,
): Finder {
  const reader = useRef<Reader | null>(null);
  const [loaded, setLoaded] = useState<Reader | null>(null);
  const [state, setState] = useState(NOTHING);
  const [limit, setLimit] = useState<Zone | null>(null);
  const current = useRef(state);
  current.current = state;
  const search = useKept((kept) => kept.search);
  const matchCase = useKept((kept) => kept.caseSensitive);
  const wholeWord = useKept((kept) => kept.wholeWord);
  const regexp = useKept((kept) => kept.regexp);
  const role = useKept((kept) => (json ? kept.role : 'all'));
  const query = useMemo<Query | null>(
    () => (open && search ? { text: search, matchCase, wholeWord, regexp, role } : null),
    [open, search, matchCase, wholeWord, regexp, role],
  );

  useEffect(() => {
    if (!isReady) return;
    let stale = false;
    void text.first(shown).then((parts) => {
      if (stale) return;
      const next = new Reader(parts);
      reader.current = next;
      setLoaded(next);
      next.outline().then(
        (outline) => !stale && view.current?.dispatch({ effects: setOutline.of(outline) }),
        () => {},
      );
    });
    return () => {
      stale = true;
      reader.current?.close();
      reader.current = null;
      setLoaded(null);
    };
  }, [text, shown, isReady, view]);

  /** Where the search started, and the match picked from there. */
  const origin = useRef({ from: 0, hit: -1 });
  /**
   * Adding or removing a character still searches from the old place; it only moves when the user places the
   * cursor elsewhere.
   */
  const startOf = useCallback(() => {
    const at = view.current?.state.selection.main.from ?? 0;
    if (at !== origin.current.hit) origin.current = { from: at, hit: -1 };
    return origin.current.from;
  }, [view]);

  /**
   * The find bar was already open when the pane was rebuilt: only highlight again, without scrolling and
   * without taking the selection as the search term.
   */
  const isResuming = useRef(open && isBack);
  const show = useCallback(
    (found: Found, index: number) => {
      const now = view.current;
      if (!now) return;
      const from = found.starts[index];
      const marks = setMarks.of({ found, current: index });
      if (from === undefined || isResuming.current) now.dispatch({ effects: marks });
      else {
        origin.current.hit = from;
        reveal(now, from, found.ends[index] ?? from, marks);
      }
      now.plugin(ruler)?.show(found.starts, found.ends, index);
      isResuming.current = false;
      setState({ found, current: index, problem: null });
    },
    [view],
  );
  /**
   * Highlights the visible part for the new text at once, so old colors do not linger while the whole body is
   * searched.
   */
  const glance = useCallback(
    (wanted: Query) => {
      const now = view.current;
      if (!now) return;
      const start = startOf();
      const found = matchIn(now, GLANCE, (seen) => findAll(seen, wanted));
      const index = found.starts.findIndex((from) => from >= start);
      now.dispatch({ effects: setMarks.of({ found, current: index }) });
    },
    [view, startOf],
  );

  /** Sets or clears the limiting zone, with its highlight. */
  const narrow = useCallback(
    (next: Zone | null) => {
      if (view.current?.state.field(zone, false) !== undefined) {
        view.current.dispatch({ effects: setZone.of(next) });
      }
      setLimit(next);
    },
    [view],
  );

  // Opened with a few words selected it searches for them; several lines selected, it searches within them.
  useEffect(() => {
    const now = view.current;
    if (!open || !now) return;
    if (isResuming.current) return () => narrow(null);
    const { from, to } = now.state.selection.main;
    const { doc } = now.state;
    const selected = now.state.sliceDoc(from, to);
    if (doc.lineAt(from).number !== doc.lineAt(to).number) narrow({ from, to });
    else if (selected && selected.length <= 200) {
      useKept.setState({ search: selected, regexp: false });
    }
    return () => narrow(null);
  }, [open, view, narrow]);

  useEffect(() => {
    const clear = (problem: State['problem'] = null) => {
      const now = view.current;
      now?.dispatch({ effects: setMarks.of({ found: null, current: -1 }) });
      now?.plugin(ruler)?.show([], [], -1);
      setState({ ...NOTHING, problem });
    };
    if (!query) {
      if (current.current !== NOTHING) clear();
      return;
    }
    if (!loaded) return;
    let stale = false;
    // A regular expression can run forever, while field names and the zone need the whole body read.
    if (!query.regexp && query.role === 'all' && !limit) glance(query);
    const search = () => {
      loaded.find(query).then(
        (all) => {
          if (stale) return;
          const found = limit ? within(all, limit) : all;
          show(found, found.starts.length ? nearest(found.starts, startOf()) : -1);
        },
        (error) => {
          if (stale) return;
          clear(
            error instanceof TooSlow
              ? {
                  short: t('Took too long'),
                  why: t('This expression took too long and was stopped'),
                }
              : { short: t('Invalid expression'), why: t('Invalid regular expression') },
          );
        },
      );
    };
    const timer = text.length > LONG ? setTimeout(search, TYPING) : undefined;
    if (timer === undefined) search();
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  }, [loaded, query, limit, show, glance, startOf, view, text]);

  const step = useCallback(
    (way: 1 | -1) => {
      const { found, current: index } = current.current;
      const count = found?.starts.length;
      remember();
      if (!found || !count) return;
      const next = (index + way + count) % count;
      const from = found.starts[next] ?? 0;
      origin.current = { from, hit: from };
      show(found, next);
    },
    [show],
  );

  const selectAll = () => {
    const now = view.current;
    const { found, current: index } = state;
    if (!now || !found?.starts.length) return;
    const ranges = Array.from(found.starts.slice(0, MOST), (from, at) =>
      EditorSelection.range(from, found.ends[at] ?? from),
    );
    const main = Math.min(Math.max(index, 0), ranges.length - 1);
    now.dispatch({ selection: EditorSelection.create(ranges, main) });
    now.focus();
  };

  const toggleZone = () => {
    if (limit) {
      narrow(null);
      return true;
    }
    const selected = view.current?.state.selection.main;
    // The current match is selected too, but it is not a zone the user chose.
    const isHit = selected && state.found?.starts[state.current] === selected.from;
    if (!selected || selected.empty || isHit) return false;
    narrow({ from: selected.from, to: selected.to });
    return true;
  };

  return {
    count: state.found?.starts.length ?? 0,
    more: state.found?.more ?? false,
    current: state.current,
    problem: state.problem,
    zoned: limit !== null,
    // A new query is searched again by the effect above.
    seek: () => {},
    step,
    selectAll,
    toggleZone,
    close: () => {
      remember();
      onClose();
    },
  };
}

/** Matches lying entirely inside one range. */
function within({ starts, ends, more }: Found, { from, to }: Zone): Found {
  const inside = (_: number, at: number) => (starts[at] ?? 0) >= from && (ends[at] ?? 0) <= to;
  return { starts: starts.filter(inside), ends: ends.filter(inside), more };
}
