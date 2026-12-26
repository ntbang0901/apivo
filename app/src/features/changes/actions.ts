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
    'Lưu trước thì bản đang có cũng nằm trong lịch sử, muốn quay lại lúc nào cũng được.',
  );
  if (!(await saveFirst([], why, [item]))) return false;
  // Lời gọi này trả về rỗng, nên phải tự đánh dấu là đã xong.
  const done = await attempt(t('Chưa đưa về được'), async () => {
    await call('change.restore', { item, reference, ...(parts ? { parts } : {}) });
    return true;
  });
  if (!done) return false;
  historyMoved();
  toast(t('Đã đưa về bản cũ'), {
    kind: 'ok',
    description: t('Bản trước đó vẫn nằm trong lịch sử.'),
  });
  return true;
}
