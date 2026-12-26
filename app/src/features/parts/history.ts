import type { Spot } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { suggestName } from '@/state/drafts';
import { nodeOf } from '@/state/tree';
import { confirm } from '@/ui/dialogs';
import { toast } from '@/ui/toast';
import { attempt } from './items';

/** Kiểu dữ liệu khi kéo các lần gửi, để cây collection nhận ra và lưu chúng vào chỗ thả. */
export const HISTORY_DRAG = 'application/x-s1post-history';

/**
 * Lưu request của các lần gửi vào cây, lần gửi trước đứng trước. `name` chỉ dùng khi lưu một cái.
 */
export async function saveSends(ids: number[], place: Spot, name?: string): Promise<void> {
  const created: string[] = [];
  let unreadable = 0;
  await attempt(t('Chưa lưu được'), async () => {
    let { index } = place;
    for (const id of ids.toSorted((a, b) => a - b)) {
      const { doc, exact } = await call('history.request', { id });
      if (!exact) unreadable++;
      const spot = index === undefined ? place : { ...place, index: index++ };
      const named = { ...doc, name: name ?? suggestName(doc) };
      const item = await call('item.create', { doc: { kind: 'request', ...named }, place: spot });
      created.push(item.id);
    }
  });
  // Giữa chừng bị lỗi thì những request đã lưu vẫn còn, nên vẫn báo và vẫn cho hoàn tác.
  if (!created.length) return;
  const where = nodeOf(place.parent)?.name ?? '';
  toast(t('Đã lưu {count} request vào “{where}”', { count: created.length, where }), {
    kind: unreadable ? 'warn' : 'ok',
    description: unreadable
      ? t('Mật khẩu gõ thẳng trong request không đọc lại được, nên chỉ còn là ****.')
      : undefined,
    action: {
      label: t('Hoàn tác'),
      run: () => void attempt(t('Chưa hoàn tác được'), () => call('item.remove', { ids: created })),
    },
  });
}

/** Xóa hẳn mọi lần gửi chưa ghim. Không lấy lại được nên phải hỏi. */
export async function clearHistory(): Promise<void> {
  const usage = await attempt(t('Chưa đọc được lịch sử'), () => call('history.usage'));
  if (!usage) return;
  const count = usage.count - usage.kept;
  if (!count) {
    toast(usage.kept ? t('Chỉ còn những lần gửi đã ghim') : t('Lịch sử đang trống'));
    return;
  }
  const ok = await confirm({
    title: t('Xóa lịch sử của workspace này?'),
    message: usage.kept
      ? t('{count} lần gửi bị xóa hẳn khỏi máy. {kept} lần đã ghim được giữ lại.', {
          count,
          kept: usage.kept,
        })
      : t('{count} lần gửi bị xóa hẳn khỏi máy, không lấy lại được.', { count }),
    confirmLabel: t('Xóa lịch sử'),
    danger: true,
  });
  if (!ok) return;
  await attempt(t('Chưa xóa được lịch sử'), async () => {
    await call('history.clear');
    toast(t('Đã xóa lịch sử gửi'), { kind: 'ok' });
  });
}
