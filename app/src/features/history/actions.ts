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

/** Các dòng đang có trong bộ nhớ, dù nằm ở danh sách nào. */
export function entriesOf(ids: Iterable<number>): HistoryEntry[] {
  const known = new Map(
    Object.values(useFeeds.getState()).flatMap(({ entries }) =>
      entries.map((entry) => [entry.id, entry] as const),
    ),
  );
  return [...ids].map((id) => known.get(id)).filter((entry) => entry !== undefined);
}

/**
 * Những lần gửi mà lệnh trong bảng lệnh và phím tắt tác động tới: các dòng đang chọn khi mục Lịch sử
 * đang mở, không thì là lần gửi đang hiện trong khung response.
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

/** Xóa xong thì đứng ở dòng ngay dưới, để xóa tiếp được bằng bàn phím. */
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

/** Không hỏi lại mà cho hoàn tác. Trả về đã xóa được hay chưa. */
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

/** Xóa một lần gửi của tab `id`. Đang xem nó thì sang lần ngay dưới, để xóa tiếp được bằng bàn phím. */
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

/** Lần gửi đã ghim không bị dọn đi khi lịch sử đầy, và còn lại khi xóa hết. */
export async function keepSends(ids: number[], kept: boolean): Promise<void> {
  await attempt(t("Couldn't pin"), () => call('history.keep', { ids, kept }));
}
