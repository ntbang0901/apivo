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

/** The response pane is showing an older send. */
export interface Viewing {
  opened: OpenedHistory;
  /** The result shown before browsing history. */
  latest: SendReport | null;
  isNewest: boolean;
}

export const useViewings = create<Record<string, Viewing>>(() => ({}));

/** Sending again replaces the result, and then it is no longer viewing an old one. */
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

/** The history row matching the shown result. */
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

/** Shows an older send in request `id`'s response pane. */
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

/**
 * Puts the last send back in an empty response pane, as it was before the tab or the app was closed. A
 * result that arrives while it is being read stays.
 */
export async function resumeSend(id: string, entry: number): Promise<void> {
  const isHere = whileHere();
  const opened = await call('history.open', { id: entry });
  const { reports, sending } = useSends.getState();
  if (isHere() && docOf(id) && !reports[id] && !(id in sending)) view(id, opened, true);
}

export const showSendOrSay = (id: string, entry: number): Promise<unknown> =>
  attempt(t("Couldn't open this send"), () => showSend(id, entry));

export async function showNewest(id: string): Promise<void> {
  await attempt(t("Couldn't open this send"), async () => {
    const latest = viewingOf(id)?.latest;
    const newest = await newestOf(ownerOf(id));
    // With history off the result in memory has no row, but is still the latest.
    if (latest && (latest.history ?? newest ?? 0) >= (newest ?? 0)) showReport(id, latest);
    else if (newest !== null) await showSend(id, newest);
  });
}

/** This send was just deleted, so "Back to latest" must not return to it. */
export function forgetSend(id: string, entry: number): void {
  const viewing = useViewings.getState()[id];
  if (viewing?.latest?.history === entry)
    useViewings.setState({ [id]: { ...viewing, latest: null } });
}

/** Moves to the older (`1`) or newer (`-1`) send of the same request. */
export async function stepSend(id: string, by: 1 | -1): Promise<void> {
  await attempt(t("Couldn't open this send"), async () => {
    const owner = ownerOf(id);
    await openFeed(owner, { item: owner });
    const entries = () => feedOf(owner)?.entries ?? [];
    const place = () => entries().findIndex((entry) => entry.id === shownEntry(id));
    if (place() === entries().length - 1) await readMore(owner);
    const next = entries()[place() + by];
    if (next) await showSend(id, next.id);
    else toast(by > 0 ? t('No older sends') : t('This is the newest send'));
  });
}

type Content = Omit<RequestDoc, 'name' | 'description' | 'tags' | 'examples'>;

/** What decides how a request is sent. Name, description and examples are the file's business. */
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

/** The request being edited differs from when the viewed send was sent. */
export function useDiffers(id: string): boolean {
  const viewing = useViewing(id);
  const doc = useDocs(({ docs }) => docs[id]?.doc);
  return Boolean(viewing && doc?.kind === 'request' && !isSame(doc, viewing.opened.request.doc));
}

/** While viewing a send, showing only the time is not enough. */
export function useNews(id: string): boolean {
  const viewing = useViewing(id);
  const differs = useDiffers(id);
  if (!viewing) return false;
  const { latest, isNewest, opened } = viewing;
  return Boolean(latest) || !isNewest || differs || !opened.bodySaved || !opened.request.exact;
}

/** The tab of `id` is open and its editor content is exactly as sent. */
export function holdsNow(id: string, sent: RequestDoc): boolean {
  const doc = docOf(id)?.doc;
  return doc?.kind === 'request' && isSame(doc, sent);
}

/** Puts the sent content into the editor. It reaches the file only when the user saves. */
export function restoreRequest(id: string): void {
  const viewing = viewingOf(id);
  const doc = docOf(id)?.doc;
  if (!viewing || doc?.kind !== 'request') return;
  const before = contentOf(doc);
  editDoc<'request'>(id, contentOf(viewing.opened.request.doc));
  toast(t('Request restored as it was sent'), {
    kind: 'ok',
    action: { label: t('Undo'), run: () => editDoc<'request'>(id, before) },
  });
}

onEngine('historyAdded', ({ entry: { item } }) => {
  if (!item) return;
  for (const [id, viewing] of Object.entries(useViewings.getState())) {
    if (viewing.isNewest && viewing.opened.request.entry.item === item)
      useViewings.setState({ [id]: { ...viewing, isNewest: false } });
  }
});

/** Returns to the latest, so reopening the tab does not show an old send as if just done. */
function leave(id: string): void {
  const viewing = viewingOf(id);
  if (viewing?.latest) showReport(id, viewing.latest);
  else if (viewing) clearReport(id);
}

let place = currentWorkspace();
useDocs.subscribe(({ docs }, before) => {
  if (docs === before.docs) return;
  // The newly opened workspace may have a request with the same ID, but the viewed send is not its.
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
