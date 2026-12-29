import { defaultKeymap } from '@codemirror/commands';
import {
  bracketMatching,
  codeFolding,
  foldEffect,
  foldGutter,
  foldKeymap,
  foldService,
  foldState,
  unfoldAll,
  unfoldEffect,
} from '@codemirror/language';
import {
  Compartment,
  EditorState,
  type Extension,
  Facet,
  StateEffect,
  StateField,
} from '@codemirror/state';
import {
  Decoration,
  type DecorationSet,
  drawSelection,
  EditorView,
  highlightActiveLine,
  highlightActiveLineGutter,
  highlightSpecialChars,
  keymap,
  lineNumbers,
  ViewPlugin,
  type ViewUpdate,
} from '@codemirror/view';
import { ruler } from '@/editor/find/ruler';
import { zone, zoneMark } from '@/editor/find/zone';
import { phrases } from '@/editor/phrases';
import { editorTheme } from '@/editor/theme';
import { t } from '@/i18n';
import type { Found } from './find';
import { indentGuides } from './guides';
import { type Link, linksIn } from './links';
import type { Outline } from './outline';
import { parseAhead } from './parseAhead';

export const language = new Compartment();
export const preferences = new Compartment();
export const callbacks = new Compartment();

export const setOutline = StateEffect.define<Outline>();

const outlineField = StateField.define<Outline | null>({
  create: () => null,
  update: (outline, { effects }) =>
    effects.findLast((effect) => effect.is(setOutline))?.value ?? outline,
});

interface Marks {
  found: Found | null;
  current: number;
}

export const setMarks = StateEffect.define<Marks>();

const marksField = StateField.define<Marks>({
  create: () => ({ found: null, current: -1 }),
  update: (marks, { effects }) => effects.findLast((effect) => effect.is(setMarks))?.value ?? marks,
});

const isFolding = ({ transactions }: ViewUpdate) =>
  transactions.some(({ effects }) => effects.some((effect) => effect.is(setOutline)));

/** A read-only pane: no history, bracket closing or suggestions, so millions of lines stay light. */
export function viewerExtensions(label: string, look: Extension): Extension {
  return [
    highlightSpecialChars(),
    drawSelection(),
    codeFolding(),
    highlightActiveLine(),
    highlightActiveLineGutter(),
    bracketMatching(),
    indentGuides,
    outlineField,
    marksField,
    foldService.of(foldAt),
    parseAhead,
    marksInView,
    linksInView,
    editorTheme,
    phrases(),
    EditorView.contentAttributes.of({ 'aria-label': label, spellcheck: 'false' }),
    EditorState.readOnly.of(true),
    // For the find box: select all matches, color the limiting zone, mark matches on the right edge.
    EditorState.allowMultipleSelections.of(true),
    zone,
    zoneMark,
    ruler,
    keymap.of([...defaultKeymap, ...foldKeymap]),
    language.of([]),
    preferences.of(look),
    callbacks.of([]),
  ];
}

export const reading = (wrap: boolean, numbers: boolean): Extension => [
  wrap ? EditorView.lineWrapping : [],
  numbers ? lineNumbers() : [],
  foldGutter({ openText: '⌄', closedText: '›', foldingChanged: isFolding }),
];

function foldAt(state: EditorState, from: number): { from: number; to: number } | null {
  const outline = state.field(outlineField);
  const line = state.doc.lineAt(from);
  const end = outline?.ends[line.number - 1];
  if (!end) return null;
  if (end <= state.doc.lines) {
    const closing = state.doc.line(end);
    // Keeps the closing sign on the same line as the opening one.
    const lead = /^\s*(?=[}\])]|<\/)/.exec(closing.text)?.[0];
    if (lead !== undefined) return { from: line.to, to: closing.from + lead.length };
  }
  return { from: line.to, to: state.doc.line(end - 1).to };
}

/** Beyond this, folding takes long enough to stall. */
const MOST_FOLDS = 20_000;

/** Folds everything at exactly this level. Without `depth` it folds every level inside the root. */
export function foldDepth(view: EditorView, depth?: number): void {
  const outline = view.state.field(outlineField);
  if (!outline) return;
  const { ends, depths } = outline;
  const rootHasBrother = ends[0] !== undefined && ends[0] > 0 && ends[0] < depths.length;
  const top = rootHasBrother ? 0 : 1;
  const linesAt = (accepts: (level: number) => boolean) => {
    const found: number[] = [];
    for (let index = 0; index < ends.length && found.length <= MOST_FOLDS; index++) {
      if (ends[index] && accepts(depths[index] ?? 0)) found.push(index + 1);
    }
    return found;
  };
  let lines = linesAt(depth === undefined ? (level) => level >= top : (level) => level === depth);
  if (depth === undefined && lines.length > MOST_FOLDS) lines = linesAt((level) => level === top);
  const { doc } = view.state;
  const folds = lines.slice(0, MOST_FOLDS).flatMap((number) => {
    const range = foldAt(view.state, doc.line(number).from);
    return range && range.to > range.from ? [foldEffect.of(range)] : [];
  });
  unfoldAll(view);
  view.dispatch({ effects: folds });
}

/** The find box covers this many pixels at the top of the pane. */
const COVERED = 56;

/** This place is already in view, not hidden by the find box. */
function isSeen(view: EditorView, at: number): boolean {
  const { from, to } = view.viewport;
  const spot = at >= from && at <= to ? view.coordsAtPos(at) : null;
  if (!spot) return false;
  const { top, left } = view.scrollDOM.getBoundingClientRect();
  const { clientHeight, clientWidth } = view.scrollDOM;
  return (
    spot.top >= top + COVERED &&
    spot.bottom <= top + clientHeight &&
    spot.left >= left &&
    spot.left <= left + clientWidth
  );
}

/** Selects a stretch and unfolds what hides it. Already visible, the text holds still. */
export function reveal(
  view: EditorView,
  from: number,
  to: number,
  ...effects: StateEffect<unknown>[]
): void {
  if (!isSeen(view, from)) effects.push(EditorView.scrollIntoView(from, { y: 'center' }));
  view.state.field(foldState, false)?.between(from, to, (start, end) => {
    if (start < to && end > from) effects.push(unfoldEffect.of({ from: start, to: end }));
  });
  view.dispatch({ selection: { anchor: from, head: to }, effects });
}

/** Searches only the visible part, returning positions relative to the whole text. */
export function matchIn(view: EditorView, most: number, find: (text: string) => Found): Found {
  const starts: number[] = [];
  const ends: number[] = [];
  for (const { from, to } of view.visibleRanges) {
    const found = find(view.state.sliceDoc(from, Math.min(to, from + most)));
    for (const start of found.starts) starts.push(from + start);
    for (const end of found.ends) ends.push(from + end);
  }
  return { starts: Uint32Array.from(starts), ends: Uint32Array.from(ends), more: false };
}

const match = Decoration.mark({ class: 'cm-searchMatch' });
const chosen = Decoration.mark({ class: 'cm-searchMatch cm-searchMatch-selected' });
/** One long line can hold tens of thousands of matches in view. */
const MOST_MARKS = 3000;

/** Only highlights matches in view. */
const marksInView = ViewPlugin.define(
  (view) => ({
    marks: paintMarks(view),
    update(update: ViewUpdate) {
      const isNew = update.startState.field(marksField) !== update.state.field(marksField);
      if (isNew || update.docChanged || update.viewportChanged)
        this.marks = paintMarks(update.view);
    },
  }),
  { decorations: (plugin) => plugin.marks },
);

function paintMarks(view: EditorView): DecorationSet {
  const { found, current } = view.state.field(marksField);
  if (!found) return Decoration.none;
  const { starts, ends } = found;
  const ranges = [];
  for (const { from, to } of view.visibleRanges) {
    for (let index = firstEndingAfter(ends, from); index < starts.length; index++) {
      const start = starts[index] ?? 0;
      const end = ends[index] ?? 0;
      if (start >= to || ranges.length >= MOST_MARKS) break;
      if (end > view.state.doc.length) break;
      ranges.push((index === current ? chosen : match).range(start, end));
    }
  }
  return Decoration.set(ranges, true);
}

function firstEndingAfter(ends: Uint32Array, at: number): number {
  let low = 0;
  let high = ends.length;
  while (low < high) {
    const middle = (low + high) >> 1;
    if ((ends[middle] ?? 0) <= at) low = middle + 1;
    else high = middle;
  }
  return low;
}

/** The text is HTML or XML, so `&amp;` in a link is an `&`. */
export const markup = Facet.define<boolean, boolean>({ combine: (all) => all.some(Boolean) });

const mac = /Mac|iPhone|iPad/.test(navigator.platform);

const linksInView = ViewPlugin.define(
  (view) => ({
    links: paintLinks(view),
    update(update: ViewUpdate) {
      if (update.docChanged || update.viewportChanged) this.links = paintLinks(update.view);
    },
  }),
  { decorations: (plugin) => plugin.links },
);

function paintLinks(view: EditorView): DecorationSet {
  const title = mac
    ? t('⌘-click to open as a new request')
    : t('Ctrl-click to open as a new request');
  const link = Decoration.mark({ class: 'cm-body-link', attributes: { title } });
  const ranges = view.visibleRanges.flatMap(({ from, to }) =>
    linksIn(view.state.sliceDoc(from, to), from).map((one) => link.range(one.from, one.to)),
  );
  return Decoration.set(ranges, true);
}

/** A link longer than this is not meant to be clicked. */
const REACH = 4000;

export function linkAt(view: EditorView, at: number): Link | undefined {
  const line = view.state.doc.lineAt(at);
  const from = Math.max(line.from, at - REACH);
  const text = view.state.sliceDoc(from, Math.min(line.to, at + REACH));
  return linksIn(text, from, view.state.facet(markup)).find(
    (one) => one.from <= at && at <= one.to,
  );
}
