import { call } from '@/engine/client';
import { t } from '@/i18n';
import { toast, toastError } from '@/ui/toast';
import { undoable } from '../undo';

/** Xóa các tin của một phiên, còn lấy lại được. */
export async function clearMessages(log: string): Promise<void> {
  try {
    await call('live.clear', { log });
    undoable(t('Messages cleared'), async () => {
      if (await call('live.restore', { log })) return;
      toast(t("The cleared messages can't be brought back anymore"), { kind: 'warn' });
    });
  } catch (error) {
    toastError(t("Couldn't clear the messages"), error);
  }
}
