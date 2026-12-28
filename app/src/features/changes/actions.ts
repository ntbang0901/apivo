import { call } from '@/engine/client';
import { historyMoved } from '@/features/parts/historyStamp';
import { attempt } from '@/features/parts/items';
import { saveFirst } from '@/features/parts/saveFirst';
import { t } from '@/i18n';
import { toast } from '@/ui/toast';

/**
 * Đưa một phần tử về như ở một bản. `parts` là chỉ những phần này. `false` khi không đưa về được hoặc
 * người dùng đổi ý.
 */
export async function restoreItem(
  item: string,
  reference: string,
  parts?: string[],
): Promise<boolean> {
  const why = t(
    'Saving first puts the current version in the history too, so you can always come back to it.',
  );
  if (!(await saveFirst([], why, [item]))) return false;
  // Lời gọi này trả về rỗng, nên phải tự đánh dấu là đã xong.
  const done = await attempt(t('Could not restore'), async () => {
    await call('change.restore', { item, reference, ...(parts ? { parts } : {}) });
    return true;
  });
  if (!done) return false;
  historyMoved();
  toast(t('Restored the old version'), {
    kind: 'ok',
    description: t('The version before that is still in the history.'),
  });
  return true;
}
