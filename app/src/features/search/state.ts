import { create } from 'zustand';
import type { SearchPlace, SearchResult, SearchScope } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { fold } from '@/search/match';
import { useDocs } from '@/state/docs';
import { useSession } from '@/state/session';
import { type Row, toggled } from './rows';

/** Những gì người dùng đang tìm. Đổi bất cứ thứ gì ở đây là phải tìm lại. */
export interface Wanted {
  text: string;
  /** Phân biệt hoa thường. */
  exactCase: boolean;
  word: boolean;
  regex: boolean;
  /** Phân biệt dấu. `null` là tự chọn: gõ có dấu thì mới phân biệt. */
  marks: boolean | null;
  places: SearchPlace[];
  methods: string[];
  tags: string[];
  within: string | null;
}

interface SearchState {
  wanted: Wanted;
  /** Chữ thay vào. `null` khi ô thay đang đóng. */
  next: string | null;
  result: SearchResult | null;
  problem: string | null;
  busy: boolean;
  /** Phần tử đang thu gọn. */
  folded: Record<string, true>;
  /** Những chỗ bỏ chọn khi thay: cả phần tử, hoặc từng chỗ theo `keyOf`. */
  skipped: Record<string, true>;
  /** Tăng lên mỗi lần cần đưa con trỏ vào ô tìm. */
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

/** Gõ nhanh thì chỉ tìm chữ cuối cùng. */
const TYPING = 90;
/** Tìm thường xong trong vài mili giây, hiện vòng quay ngay sẽ thành nháy màn hình. */
const SLOW = 200;

let timer: ReturnType<typeof setTimeout> | undefined;
let latest = 0;
let current: Promise<void> = Promise.resolve();
let running: string | null = null;

export const usesMarks = ({ marks, text }: Wanted): boolean =>
  marks ?? fold(text) !== text.toLowerCase();

/** Mọi bản đang sửa khác với file, để tìm trên đúng thứ người dùng đang thấy. */
export function draftsNow(): SearchScope['drafts'] {
  return Object.values(useDocs.getState().docs)
    .filter(({ dirty, saved }) => dirty || !saved)
    .map(({ id, doc, parent }) => ({ id, doc, ...(parent ? { parent } : {}) }));
}

export function scopeOf(wanted: Wanted): SearchScope {
  const { text, exactCase, word, regex, places, methods, tags, within } = wanted;
  return {
    query: { text, case: exactCase, marks: usesMarks(wanted), word, regex },
    filter: { places, methods, tags, ...(within ? { within } : {}) },
    drafts: draftsNow(),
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

/** Bỏ mọi thứ đang lọc, giữ chữ đang tìm. */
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

// Kết quả và folder đang chọn chỉ có nghĩa trong workspace của chúng.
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

/** Đợi tới khi kết quả đúng với chữ vừa gõ. */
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

/** Mở ô tìm, có thể kèm sẵn chữ cần tìm và nơi cần tìm. */
export function askSearch(change: Partial<Wanted> = {}): void {
  useSearch.setState(({ asked }) => ({ asked: asked + 1 }));
  if (Object.keys(change).length) want(change);
}
