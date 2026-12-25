import type { HistoryEntry } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { toast } from '@/ui/toast';
import { attempt } from '../parts/items';
import { dropEntries, EVERYTHING, feedOf, useFeeds } from './feeds';
import { select, useHistoryView } from './view';

/** Các dòng đang có trong bộ nhớ, dù nằm ở danh sách nào. */
export function entriesOf(ids: Iterable<number>): HistoryEntry[] {
  const known = new Map(
    Object.values(useFeeds.getState()).flatMap(({ entries }) =>
      entries.map((entry) => [entry.id, entry] as const),
    ),
  );
  return [...ids].map((id) => known.get(id)).filter((entry) => entry !== undefined);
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

/** Không hỏi lại mà cho hoàn tác. */
export async function removeSends(ids: number[]): Promise<void> {
  if (!ids.length) return;
  const isDone = await attempt(t('Chưa xóa được'), async () => {
    await call('history.remove', { ids });
    return true;
  });
  if (!isDone) return;
  moveCursorPast(ids);
  dropEntries(ids);
  toast(t('Đã xóa {count} lần gửi khỏi lịch sử', { count: ids.length }), {
    action: {
      label: t('Hoàn tác'),
      run: () => void attempt(t('Chưa hoàn tác được'), () => call('history.restore', { ids })),
    },
  });
}

/** Lần gửi đã ghim không bị dọn đi khi lịch sử đầy, và còn lại khi xóa hết. */
export async function keepSends(ids: number[], kept: boolean): Promise<void> {
  await attempt(t('Chưa ghim được'), () => call('history.keep', { ids, kept }));
}
