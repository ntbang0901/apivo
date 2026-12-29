import type { HistoryEntry, SentRequest } from '@/engine/api';
import { call, whileHere } from '@/engine/client';
import { t } from '@/i18n';
import { newRequest, openDoc } from '@/state/docs';
import { openItem } from '@/state/tabs';
import { nodeOf } from '@/state/tree';
import { attempt } from '../parts/items';
import { holdsNow, shownEntry, showSend, view } from './viewing';

/** The tab already opened from a send of an unsaved request. */
const reopened = new Map<number, string>();
const opening = new Map<number, Promise<string | null>>();

export const isSaved = (item: string | null): item is string => nodeOf(item)?.kind === 'request';

/**
 * Reopens a send. A saved request opens itself, keeping what is being edited, with only the response pane
 * showing the old result. An unsaved request becomes a new tab with exactly what was sent.
 */
export async function openEntry(
  entry: HistoryEntry,
  options: { preview?: boolean; beside?: boolean } = {},
): Promise<void> {
  // A double click is two clicks: the second shares the first's result.
  const work = opening.get(entry.id) ?? prepare(entry);
  opening.set(entry.id, work);
  const id = await work.finally(() => opening.delete(entry.id));
  if (id) openItem(id, options);
}

function prepare(entry: HistoryEntry): Promise<string | null> {
  return attempt(t("Couldn't open this send"), async () => {
    const isHere = whileHere();
    const { item } = entry;
    if (isSaved(item)) {
      await openDoc(item);
      if (isHere()) await showSend(item, entry.id);
      return isHere() ? item : null;
    }
    const opened = await call('history.open', { id: entry.id });
    if (!isHere()) return null;
    const id = tabFor(opened.request);
    if (id === item) await showSend(id, entry.id);
    else if (shownEntry(id) !== entry.id) view(id, opened, true);
    return isHere() ? id : null;
  });
}

/**
 * Reuses the tab while it still holds that exact content, otherwise opens a new one so edits are not
 * overwritten.
 */
export function tabFor({ entry, doc, parent }: SentRequest): string {
  const known = [entry.item, reopened.get(entry.id)].find((id) => id && holdsNow(id, doc));
  if (known) return known;
  const id = newRequest(doc, nodeOf(parent) ? parent : null, { copied: true });
  reopened.set(entry.id, id);
  return id;
}
