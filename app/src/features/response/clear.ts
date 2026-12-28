import { create } from 'zustand';
import type { SendReport } from '@/engine/api';
import { t } from '@/i18n';
import { keepApart } from '@/state/apart';
import { clearReport, showReport, useSends } from '@/state/send';
import { undoable } from '../parts/undo';

/** Request vừa được xóa response. Lần gửi trước mà hiện ra ngay thì xóa cũng như không. */
export const useCleared = create<Record<string, true>>(() => ({}));
keepApart(useCleared.getState, (all) => useCleared.setState(all, true));

useSends.subscribe(({ reports }) => {
  const cleared = Object.entries(useCleared.getState());
  const left = cleared.filter(([id]) => !reports[id]);
  if (left.length < cleared.length) useCleared.setState(Object.fromEntries(left), true);
});

/** Cất kết quả đang hiện. Lịch sử vẫn giữ lần gửi đó. */
export function clearResponse(id: string, report: SendReport): void {
  clearReport(id);
  useCleared.setState({ [id]: true });
  undoable(t('Response cleared'), () => {
    // Đã gửi lại thì kết quả mới đứng đó, không đè lên.
    if (!useSends.getState().reports[id]) showReport(id, report);
  });
}
