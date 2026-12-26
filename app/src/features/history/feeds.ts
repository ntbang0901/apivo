import { create } from 'zustand';
import type { HistoryEntry, HistoryFilter } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { equal } from '@/state/equal';
import { onEngine } from '@/state/events';
import { useSession } from '@/state/session';

/** Một danh sách lần gửi đang xem: của cả workspace, hoặc của một request. */
export interface Feed {
  filter: HistoryFilter;
  /** Mới nhất đứng đầu. */
  entries: HistoryEntry[];
  /** Còn dòng cũ hơn chưa tải. */
  more: boolean;
  busy: boolean;
  /** Đã đọc xong ít nhất một lần với bộ lọc này. */
  ready: boolean;
  problem: string | null;
}

export const PAGE = 200;
/** Danh sách của cả workspace. Danh sách của một request thì lấy ID của request làm khóa. */
export const EVERYTHING = '';

/** Chạy cả collection thì mỗi giây có hàng chục tin, đọc lại từng lần là quá nhiều. */
const REFRESH_DELAY = 120;

export const useFeeds = create<Record<string, Feed>>(() => ({}));
export const feedOf = (key: string): Feed | undefined => useFeeds.getState()[key];

const runs = new Map<string, number>();
const timers = new Map<string, ReturnType<typeof setTimeout>>();

function put(key: string, change: Partial<Feed>): void {
  useFeeds.setState((feeds) => (feeds[key] ? { [key]: { ...feeds[key], ...change } } : {}));
}

async function read(key: string, page: { limit: number; before?: number }): Promise<void> {
  const feed = feedOf(key);
  if (!feed) return;
  const run = (runs.get(key) ?? 0) + 1;
  runs.set(key, run);
  const isLatest = () => runs.get(key) === run && feedOf(key) !== undefined;
  put(key, { busy: true });
  try {
    const found = await call('history.list', { ...feed.filter, ...page });
    if (!isLatest()) return;
    put(key, {
      entries: page.before ? [...(feedOf(key)?.entries ?? []), ...found] : found,
      more: found.length === page.limit,
      busy: false,
      ready: true,
      problem: null,
    });
  } catch (error) {
    if (isLatest()) put(key, { busy: false, problem: errorMessage(error) });
  }
}

/** Đọc danh sách nếu chưa có. Đổi bộ lọc thì nội dung cũ còn đó cho tới khi có nội dung mới. */
export async function openFeed(key: string, filter: HistoryFilter): Promise<void> {
  const known = feedOf(key);
  if (known && equal(known.filter, filter) && (known.ready || known.busy)) return;
  const blank = { entries: [], more: false, ready: false };
  useFeeds.setState({ [key]: { ...blank, ...known, filter, busy: true, problem: null } });
  await read(key, { limit: PAGE });
}

export function closeFeed(key: string): void {
  const { [key]: closed, ...feeds } = useFeeds.getState();
  if (closed) useFeeds.setState(feeds, true);
}

export async function readMore(key: string): Promise<void> {
  const feed = feedOf(key);
  const last = feed?.entries.at(-1);
  if (!feed?.more || feed.busy || !last) return;
  await read(key, { limit: PAGE, before: last.id });
}

/** Đọc lại đúng số dòng đang có, để người đang xem ở dưới sâu không bị kéo lên đầu. */
export function refreshFeed(key: string): Promise<void> {
  const count = feedOf(key)?.entries.length ?? 0;
  return read(key, { limit: Math.max(PAGE, count) });
}

/** Bỏ ngay các dòng vừa xóa, không đợi đọc lại. */
export function dropEntries(ids: number[]): void {
  const gone = new Set(ids);
  for (const [key, { entries }] of Object.entries(useFeeds.getState())) {
    put(key, { entries: entries.filter(({ id }) => !gone.has(id)) });
  }
}

function refreshSoon(key: string): void {
  if (timers.has(key)) return;
  const timer = setTimeout(() => {
    timers.delete(key);
    void refreshFeed(key);
  }, REFRESH_DELAY);
  timers.set(key, timer);
}

const refreshAll = () => Object.keys(useFeeds.getState()).forEach(refreshSoon);
onEngine('historyChanged', refreshAll);
onEngine('resync', refreshAll);
onEngine('historyAdded', ({ entry }) => {
  for (const [key, { filter, entries, busy }] of Object.entries(useFeeds.getState())) {
    const { item, ...rest } = filter;
    if (item && item !== entry.item) continue;
    // Phần ruột mới biết dòng này có khớp bộ lọc không, và lần đọc đang dở có thể chưa thấy nó.
    if (busy || Object.keys(rest).length) refreshSoon(key);
    else if (!entries.some(({ id }) => id === entry.id)) put(key, { entries: [entry, ...entries] });
  }
});
useSession.subscribe(({ workspace }, before) => {
  if (workspace?.id === before.workspace?.id) return;
  for (const timer of timers.values()) clearTimeout(timer);
  timers.clear();
  useFeeds.setState({}, true);
});
