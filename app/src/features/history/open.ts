import type { HistoryEntry, SentRequest } from '@/engine/api';
import { call, whileHere } from '@/engine/client';
import { t } from '@/i18n';
import { newRequest, openDoc } from '@/state/docs';
import { openItem } from '@/state/tabs';
import { nodeOf } from '@/state/tree';
import { attempt } from '../parts/items';
import { holdsNow, shownEntry, showSend, view } from './viewing';

/** Tab đã mở ra từ một lần gửi của request chưa lưu. */
const reopened = new Map<number, string>();
const opening = new Map<number, Promise<string | null>>();

export const isSaved = (item: string | null): item is string => nodeOf(item)?.kind === 'request';

/**
 * Mở lại một lần gửi. Request đã lưu thì mở chính nó, chữ đang soạn giữ nguyên và chỉ khung response
 * hiện kết quả cũ. Request chưa lưu thì thành một tab mới có đúng nội dung lúc gửi.
 */
export async function openEntry(
  entry: HistoryEntry,
  options: { preview?: boolean; beside?: boolean } = {},
): Promise<void> {
  // Bấm đúp là bấm hai lần: lần sau dùng chung kết quả của lần trước.
  const work = opening.get(entry.id) ?? prepare(entry);
  opening.set(entry.id, work);
  const id = await work.finally(() => opening.delete(entry.id));
  if (id) openItem(id, options);
}

function prepare(entry: HistoryEntry): Promise<string | null> {
  return attempt(t('Chưa mở được lần gửi này'), async () => {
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

/** Tab còn giữ đúng nội dung đó thì dùng lại, không thì mở tab mới để khỏi đè lên chữ đang soạn. */
export function tabFor({ entry, doc, parent }: SentRequest): string {
  const known = [entry.item, reopened.get(entry.id)].find((id) => id && holdsNow(id, doc));
  if (known) return known;
  const id = newRequest(doc, nodeOf(parent) ? parent : null, { copied: true });
  reopened.set(entry.id, id);
  return id;
}
