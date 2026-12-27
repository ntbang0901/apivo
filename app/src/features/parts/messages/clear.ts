import { call } from '@/engine/client';
import { t } from '@/i18n';
import { toast, toastError } from '@/ui/toast';
import { undoable } from '../undo';

/** Xóa các tin của một phiên, còn lấy lại được. */
export async function clearMessages(log: string): Promise<void> {
  try {
    await call('live.clear', { log });
    undoable(t('Đã xóa các tin'), async () => {
      if (await call('live.restore', { log })) return;
      toast(t('Không còn đưa lại được các tin đã xóa'), { kind: 'warn' });
    });
  } catch (error) {
    toastError(t('Chưa xóa được các tin'), error);
  }
}
