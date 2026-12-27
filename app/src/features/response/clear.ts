import type { SendReport } from '@/engine/api';
import { t } from '@/i18n';
import { clearReport, showReport, useSends } from '@/state/send';
import { undoable } from '../parts/undo';

/** Cất kết quả đang hiện. Lịch sử vẫn giữ lần gửi đó. */
export function clearResponse(id: string, report: SendReport): void {
  clearReport(id);
  undoable(t('Đã xóa response'), () => {
    // Đã gửi lại thì kết quả mới đứng đó, không đè lên.
    if (!useSends.getState().reports[id]) showReport(id, report);
  });
}
