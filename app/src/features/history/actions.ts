import type { HistoryEntry } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { recall } from '@/state/memory';
import { activeItem } from '@/state/tabs';
import { toast } from '@/ui/toast';
import { attempt } from '../parts/items';
import { dropEntries, EVERYTHING, feedOf, useFeeds } from './feeds';
import { ownerOf } from './owners';
import { select, useHistoryView } from './view';
import { forgetSend, shownEntry, showSendOrSay, viewingOf } from './viewing';

/** The rows held in memory, whichever list they are in. */
export function entriesOf(ids: Iterable<number>): HistoryEntry[] {
  const known = new Map(
    Object.values(useFeeds.getState()).flatMap(({ entries }) =>
      entries.map((entry) => [entry.id, entry] as const),
    ),
  );
  return [...ids].map((id) => known.get(id)).filter((entry) => entry !== undefined);
}

/**
 * The sends that command palette actions and shortcuts act on: the selected rows when History is open,
 * otherwise the send shown in the response pane.
 */
export function targets(): HistoryEntry[] {
  const { selected } = useHistoryView.getState();
  const isOpen = recall<string | null>('sidebar', 'collections') === 'history';
  if (isOpen && selected.size) return entriesOf(selected);
  const id = activeItem();
  const shown = id && shownEntry(id);
  if (!id || !shown) return [];
  const known = entriesOf([shown]);
  const old = viewingOf(id)?.opened.request.entry;
  return known.length || !old ? known : [old];
}

/** After deleting, lands on the next row so deleting can continue by keyboard. */
function moveCursorPast(ids: number[]): void {
  const { selected } = useHistoryView.getState();
  if (!ids.some((id) => selected.has(id))) return;
  const gone = new Set(ids);
  const entries = feedOf(EVERYTHING)?.entries ?? [];
  const last = entries.findLastIndex(({ id }) => gone.has(id));
  const next = entries.slice(last + 1).find(({ id }) => !gone.has(id));
  const above = entries.slice(0, Math.max(last, 0)).findLast(({ id }) => !gone.has(id));
  const target = next ?? above;
  select(target ? [target.id] : []);
}

/** Offers undo instead of asking. Returns whether it was deleted. */
export async function removeSends(ids: number[]): Promise<boolean> {
  if (!ids.length) return false;
  const isDone = await attempt(t("Couldn't delete it"), async () => {
    await call('history.remove', { ids });
    return true;
  });
  if (!isDone) return false;
  moveCursorPast(ids);
  dropEntries(ids);
  toast(t('Removed {count} {count:send|sends} from history', { count: ids.length }), {
    action: {
      label: t('Undo'),
      run: () => void attempt(t("Couldn't undo"), () => call('history.restore', { ids })),
    },
  });
  return true;
}

/**
 * Deletes one send of tab `id`. If it was being viewed, moves to the next one, so deleting can continue by
 * keyboard.
 */
export async function removeSendOf(id: string, entry: number): Promise<void> {
  const entries = feedOf(ownerOf(id))?.entries ?? [];
  const at = entries.findIndex((one) => one.id === entry);
  if (at < 0) return;
  const next = entries[at + 1] ?? entries[at - 1];
  const wasShown = shownEntry(id) === entry;
  if (!(await removeSends([entry]))) return;
  if (wasShown && next) await showSendOrSay(id, next.id);
  forgetSend(id, entry);
}

/** Pinned sends are not evicted when history is full, and stay when clearing all. */
export async function keepSends(ids: number[], kept: boolean): Promise<void> {
  await attempt(t("Couldn't pin"), () => call('history.keep', { ids, kept }));
}
