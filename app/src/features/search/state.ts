import { create } from 'zustand';
import type { SearchPlace, SearchResult, SearchScope } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { fold } from '@/search/match';
import { editedDocs } from '@/state/docs';
import { useSession } from '@/state/session';
import { type Row, toggled } from './rows';

/** What the user is searching for. Changing anything here searches again. */
export interface Wanted {
  text: string;
  /** Case sensitive. */
  exactCase: boolean;
  word: boolean;
  regex: boolean;
  /** Accent sensitive. `null` chooses by itself: only when accents are typed. */
  marks: boolean | null;
  places: SearchPlace[];
  methods: string[];
  tags: string[];
  within: string | null;
}

interface SearchState {
  wanted: Wanted;
  /** The replacement. `null` while the replace box is closed. */
  next: string | null;
  result: SearchResult | null;
  problem: string | null;
  busy: boolean;
  /** Collapsed items. */
  folded: Record<string, true>;
  /** Places unchecked for replacing: whole items, or single places by `keyOf`. */
  skipped: Record<string, true>;
  /** Increments each time focus should go to the search box. */
  asked: number;
}

const BLANK: Wanted = {
  text: '',
  exactCase: false,
  word: false,
  regex: false,
  marks: null,
  places: [],
  methods: [],
  tags: [],
  within: null,
};

export const useSearch = create<SearchState>(() => ({
  wanted: BLANK,
  next: null,
  result: null,
  problem: null,
  busy: false,
  folded: {},
  skipped: {},
  asked: 0,
}));

/** Fast typing only searches the final text. */
const TYPING = 90;
/** Search usually takes a few milliseconds, so showing a spinner at once would flash. */
const SLOW = 200;

let timer: ReturnType<typeof setTimeout> | undefined;
let latest = 0;
let current: Promise<void> = Promise.resolve();
let running: string | null = null;

export const usesMarks = ({ marks, text }: Wanted): boolean =>
  marks ?? fold(text) !== text.toLowerCase();

export function scopeOf(wanted: Wanted): SearchScope {
  const { text, exactCase, word, regex, places, methods, tags, within } = wanted;
  return {
    query: { text, case: exactCase, marks: usesMarks(wanted), word, regex },
    filter: { places, methods, tags, ...(within ? { within } : {}) },
    drafts: editedDocs(),
  };
}

export function want(change: Partial<Wanted>): void {
  useSearch.setState(({ wanted }) => ({ wanted: { ...wanted, ...change }, skipped: {} }));
  searchSoon();
}

export function setNext(next: string | null): void {
  useSearch.setState({ next });
  searchSoon();
}

export const choose = (row: Row, chosen: boolean): void =>
  useSearch.setState(({ skipped }) => ({ skipped: toggled(skipped, row, chosen) }));

/** Drops every filter, keeping the searched text. */
export const clearFilters = () => want({ places: [], methods: [], tags: [], within: null });

export function resetSearch(): void {
  stop();
  useSearch.setState({
    wanted: BLANK,
    next: null,
    result: null,
    problem: null,
    folded: {},
    skipped: {},
  });
}

// Results and selected folders only mean something in their own workspace.
useSession.subscribe(({ workspace }, { workspace: old }) => {
  if (workspace?.id === old?.id) return;
  stop();
  useSearch.setState(({ wanted }) => ({
    wanted: { ...wanted, within: null, tags: [] },
    result: null,
    problem: null,
    folded: {},
    skipped: {},
  }));
  if (wantedText()) searchSoon();
});

const wantedText = () => useSearch.getState().wanted.text;

export function searchSoon(delay = TYPING): void {
  clearTimeout(timer);
  timer = setTimeout(() => void searchNow(), delay);
}

/** Waits until results match what was just typed. */
export const settled = (): Promise<void> => (timer === undefined ? current : searchNow());

function stop(): void {
  clearTimeout(timer);
  timer = undefined;
  latest++;
  if (running) void call('search.cancel', { search: running }).catch(() => {});
  running = null;
  useSearch.setState({ busy: false });
}

export function searchNow(): Promise<void> {
  current = search();
  return current;
}

async function search(): Promise<void> {
  stop();
  const { wanted, next } = useSearch.getState();
  if (!wanted.text) {
    useSearch.setState({ result: null, problem: null });
    return;
  }
  const turn = latest;
  const id = crypto.randomUUID();
  running = id;
  const slow = setTimeout(() => turn === latest && useSearch.setState({ busy: true }), SLOW);
  try {
    const params = { search: id, scope: scopeOf(wanted), ...(next === null ? {} : { with: next }) };
    const result = await call('search.find', params);
    if (turn === latest) useSearch.setState({ result, problem: null });
  } catch (error) {
    if (turn === latest) useSearch.setState({ result: null, problem: errorMessage(error) });
  } finally {
    clearTimeout(slow);
    if (turn === latest) {
      running = null;
      useSearch.setState({ busy: false });
    }
  }
}

/** Opens the search box, optionally with text and a place to search. */
export function askSearch(change: Partial<Wanted> = {}): void {
  useSearch.setState(({ asked }) => ({ asked: asked + 1 }));
  if (Object.keys(change).length) want(change);
}
