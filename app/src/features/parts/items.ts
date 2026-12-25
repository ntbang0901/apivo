import type { Doc, Spot } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { renameItem } from '@/state/docs';
import { isInside, nodeOf } from '@/state/tree';
import { toast, toastError } from '@/ui/toast';

/** Làm một việc và báo ở góc màn hình nếu không được. */
export async function attempt<T>(problem: string, work: () => Promise<T>): Promise<T | null> {
  try {
    return await work();
  } catch (error) {
    toastError(problem, error);
    return null;
  }
}

export async function createItem(doc: Doc, place: Spot): Promise<string | null> {
  const created = await attempt(t('Chưa tạo được'), () => call('item.create', { doc, place }));
  return created?.id ?? null;
}

export async function rename(id: string, name: string): Promise<void> {
  await attempt(t('Chưa đổi được tên'), () => renameItem(id, name));
}

export async function duplicateItems(ids: string[]): Promise<string[]> {
  const copies: string[] = [];
  await attempt(t('Chưa nhân bản được'), async () => {
    for (const id of outermost(ids)) copies.push((await call('item.duplicate', { id })).id);
  });
  return copies;
}

/** Bỏ những phần tử đã nằm trong một phần tử khác cũng được chọn. */
export function outermost(ids: string[]): string[] {
  return ids.filter((id) => !ids.some((other) => other !== id && isInside(id, other)));
}

/** Xóa là chuyển vào thùng rác, nên không hỏi lại mà cho hoàn tác. */
export async function removeItems(ids: string[]): Promise<void> {
  const items = outermost(ids);
  const [first] = items;
  if (!first) return;
  const name = nodeOf(first)?.name ?? '';
  const removed = await attempt(t('Chưa xóa được'), () => call('item.remove', { ids: items }));
  if (!removed) return;
  const title =
    items.length === 1
      ? t('Đã chuyển “{name}” vào thùng rác', { name })
      : t('Đã chuyển {count} mục vào thùng rác', { count: items.length });
  toast(title, { action: { label: t('Hoàn tác'), run: () => void restore(removed.trash) } });
}

async function restore(trash: string[]): Promise<void> {
  await attempt(t('Chưa khôi phục được'), async () => {
    for (const id of trash) await call('trash.restore', { id });
  });
}

export async function moveItems(ids: string[], place: Spot): Promise<void> {
  await attempt(t('Chưa chuyển được'), () => call('item.move', { ids: outermost(ids), place }));
}

export async function revealFile(id: string): Promise<void> {
  await attempt(t('Chưa mở được thư mục'), async () => {
    const { path } = await call('item.read', { id });
    await platform.reveal(path);
  });
}
