import { create } from 'zustand';
import type { OpenedHistory, RequestDoc, SendReport } from '@/engine/api';
import { call, currentWorkspace, whileHere } from '@/engine/client';
import { t } from '@/i18n';
import { docOf, editDoc, useDocs } from '@/state/docs';
import { equal } from '@/state/equal';
import { onEngine } from '@/state/events';
import { clearReport, showReport, useSends } from '@/state/send';
import { toast } from '@/ui/toast';
import { attempt } from '../parts/items';
import { closeFeed, feedOf, openFeed, readMore } from './feeds';
import { ownerOf, setOwner } from './owners';

/** Khung response đang hiện một lần gửi cũ. */
export interface Viewing {
  opened: OpenedHistory;
  /** Kết quả đang hiện trước khi xem lại lịch sử. */
  latest: SendReport | null;
  isNewest: boolean;
}

export const useViewings = create<Record<string, Viewing>>(() => ({}));

/** Gửi lại thì kết quả mới thay chỗ, lúc đó không còn là đang xem lần cũ nữa. */
const isShown = (viewing: Viewing | undefined, report: SendReport | undefined) =>
  viewing !== undefined && viewing.opened.report.id === report?.id;

export function viewingOf(id: string): Viewing | null {
  const viewing = useViewings.getState()[id];
  return viewing && isShown(viewing, useSends.getState().reports[id]) ? viewing : null;
}

export function useViewing(id: string): Viewing | null {
  const viewing = useViewings((state) => state[id]);
  const report = useSends((state) => state.reports[id]);
  return viewing && isShown(viewing, report) ? viewing : null;
}

/** Dòng lịch sử ứng với kết quả đang hiện. */
export const shownEntry = (id: string): number | null =>
  useSends.getState().reports[id]?.history ?? null;

export function view(id: string, opened: OpenedHistory, isNewest: boolean): void {
  const before = viewingOf(id);
  const latest = before ? before.latest : (useSends.getState().reports[id] ?? null);
  const { item } = opened.request.entry;
  if (item && item !== id) setOwner(opened.report.id, item);
  useViewings.setState({ [id]: { opened, latest, isNewest } });
  showReport(id, opened.report);
}

const newestOf = async (item: string) =>
  (await call('history.list', { item, limit: 1 }))[0]?.id ?? null;

/** Hiện một lần gửi cũ trong khung response của request `id`. */
export async function showSend(id: string, entry: number): Promise<void> {
  if (shownEntry(id) === entry) return;
  const latest = viewingOf(id)?.latest;
  if (latest?.history === entry) return showReport(id, latest);
  const isHere = whileHere();
  const [opened, newest] = await Promise.all([
    call('history.open', { id: entry }),
    newestOf(ownerOf(id)),
  ]);
  if (isHere()) view(id, opened, newest === entry);
}

export const showSendOrSay = (id: string, entry: number): Promise<unknown> =>
  attempt(t('Chưa mở được lần gửi này'), () => showSend(id, entry));

export async function showNewest(id: string): Promise<void> {
  await attempt(t('Chưa mở được lần gửi này'), async () => {
    const latest = viewingOf(id)?.latest;
    const newest = await newestOf(ownerOf(id));
    // Lịch sử đang tắt thì kết quả trong bộ nhớ không có dòng nào, nhưng vẫn là bản mới nhất.
    if (latest && (latest.history ?? newest ?? 0) >= (newest ?? 0)) showReport(id, latest);
    else if (newest !== null) await showSend(id, newest);
  });
}

/** Lần gửi này vừa bị xóa, nên "Về bản mới nhất" không được đưa về nó nữa. */
export function forgetSend(id: string, entry: number): void {
  const viewing = useViewings.getState()[id];
  if (viewing?.latest?.history === entry)
    useViewings.setState({ [id]: { ...viewing, latest: null } });
}

/** Sang lần gửi cũ hơn (`1`) hoặc mới hơn (`-1`) của cùng request. */
export async function stepSend(id: string, by: 1 | -1): Promise<void> {
  await attempt(t('Chưa mở được lần gửi này'), async () => {
    const owner = ownerOf(id);
    await openFeed(owner, { item: owner });
    const entries = () => feedOf(owner)?.entries ?? [];
    const place = () => entries().findIndex((entry) => entry.id === shownEntry(id));
    if (place() === entries().length - 1) await readMore(owner);
    const next = entries()[place() + by];
    if (next) await showSend(id, next.id);
    else toast(by > 0 ? t('Không còn lần gửi nào cũ hơn') : t('Đây là lần gửi mới nhất'));
  });
}

type Content = Omit<RequestDoc, 'name' | 'description' | 'tags' | 'examples'>;

/** Những gì quyết định request được gửi ra sao. Tên, mô tả và mẫu là chuyện của file. */
function contentOf(doc: RequestDoc): Content {
  const { method, url, params, pathParams, headers, auth, body, savedBodies } = doc;
  const { scripts, checks, settings } = doc;
  return {
    method,
    url,
    params,
    pathParams,
    headers,
    auth,
    body,
    savedBodies,
    scripts,
    checks,
    settings,
  };
}

const isSame = (doc: RequestDoc, sent: RequestDoc) => equal(contentOf(doc), contentOf(sent));

/** Request đang soạn đã khác lúc gửi lần đang xem. */
export function useDiffers(id: string): boolean {
  const viewing = useViewing(id);
  const doc = useDocs(({ docs }) => docs[id]?.doc);
  return Boolean(viewing && doc?.kind === 'request' && !isSame(doc, viewing.opened.request.doc));
}

/** Đang xem một lần gửi mà chỉ ghi giờ thôi thì chưa đủ. */
export function useNews(id: string): boolean {
  const viewing = useViewing(id);
  const differs = useDiffers(id);
  if (!viewing) return false;
  const { latest, isNewest, opened } = viewing;
  return Boolean(latest) || !isNewest || differs || !opened.bodySaved || !opened.request.exact;
}

/** Tab của `id` đang mở và nội dung trong khung soạn đúng như lúc gửi. */
export function holdsNow(id: string, sent: RequestDoc): boolean {
  const doc = docOf(id)?.doc;
  return doc?.kind === 'request' && isSame(doc, sent);
}

/** Đưa nội dung lúc gửi vào khung soạn. Chỉ lưu vào file khi người dùng bấm lưu. */
export function restoreRequest(id: string): void {
  const viewing = viewingOf(id);
  const doc = docOf(id)?.doc;
  if (!viewing || doc?.kind !== 'request') return;
  const before = contentOf(doc);
  editDoc<'request'>(id, contentOf(viewing.opened.request.doc));
  toast(t('Đã khôi phục request như lúc gửi'), {
    kind: 'ok',
    action: { label: t('Hoàn tác'), run: () => editDoc<'request'>(id, before) },
  });
}

onEngine('historyAdded', ({ entry: { item } }) => {
  if (!item) return;
  for (const [id, viewing] of Object.entries(useViewings.getState())) {
    if (viewing.isNewest && viewing.opened.request.entry.item === item)
      useViewings.setState({ [id]: { ...viewing, isNewest: false } });
  }
});

/** Về bản mới nhất, để lần sau mở lại tab không thấy lần cũ hiện ra như vừa gửi xong. */
function leave(id: string): void {
  const viewing = viewingOf(id);
  if (viewing?.latest) showReport(id, viewing.latest);
  else if (viewing) clearReport(id);
}

let place = currentWorkspace();
useDocs.subscribe(({ docs }, before) => {
  if (docs === before.docs) return;
  // Workspace vừa mở có thể có request cùng ID, nhưng lần gửi đang xem không phải của nó.
  const isHere = place === currentWorkspace();
  place = currentWorkspace();
  const viewings = Object.entries(useViewings.getState());
  const isOpen = (id: string) => isHere && docs[id] !== undefined;
  for (const [id] of viewings) if (!isOpen(id)) leave(id);
  useViewings.setState(Object.fromEntries(viewings.filter(([id]) => isOpen(id))), true);
  const used = new Set(Object.keys(docs).flatMap((id) => [id, ownerOf(id)]));
  const closed = Object.keys(before.docs).filter((id) => !docs[id]);
  for (const key of closed.flatMap((id) => [id, ownerOf(id)])) if (!used.has(key)) closeFeed(key);
});
