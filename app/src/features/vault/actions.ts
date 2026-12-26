import type { VaultItemView } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { withVault } from '@/state/vault';
import { copyText } from '@/ui/copy';
import { toast } from '@/ui/toast';
import { attempt } from '../parts/items';
import { undoable } from '../parts/undo';
import { readValue } from '../parts/vaultValue';

/** `false` khi hỏng, hoặc khi két khóa mà người dùng không mở. */
async function did(problem: string, work: () => Promise<unknown>): Promise<boolean> {
  const done = await attempt(problem, () =>
    withVault(async () => {
      await work();
      return true;
    }),
  );
  return done === true;
}

export async function removeItems(items: VaultItemView[]): Promise<boolean> {
  if (!items.length) return false;
  const ids = items.map(({ id }) => id);
  if (!(await did(t('Chưa xóa được'), () => call('vault.remove', { ids })))) return false;
  const [first] = items;
  undoable(
    items.length === 1 && first
      ? t('Đã xóa “{name}” khỏi két', { name: first.name })
      : t('Đã xóa {count} mục khỏi két', { count: items.length }),
    () => did(t('Chưa hoàn tác được'), () => call('vault.restore', { ids })),
  );
  return true;
}

export async function setEnabled(item: VaultItemView, enabled: boolean): Promise<void> {
  await did(t('Chưa đổi được'), () => call('vault.change', { id: item.id, enabled }));
}

export async function copyValue(item: VaultItemView): Promise<void> {
  const value = await readValue(item);
  if (value !== null) {
    await copyText(value, t('Đã chép giá trị của “{name}”', { name: item.name }));
  }
}

export async function lockVault(): Promise<void> {
  if (await did(t('Chưa khóa được két'), () => call('vault.lock')))
    toast(t('Đã khóa két'), { kind: 'ok' });
}
