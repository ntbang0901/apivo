import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { undoable } from '@/features/parts/undo';
import { t } from '@/i18n';
import { allTabs, removeTab } from '@/state/tabs';
import { closeRun } from '../runs';
import { changeTab, isShowing, resultOf } from '../tab';

/** Xóa rồi cho hoàn tác, không hỏi lại. */
export async function removeRuns(runs: number[]): Promise<boolean> {
  const done = await attempt(t('Chưa xóa được lần chạy'), async () => {
    await call('run.remove', { runs });
    return true;
  });
  if (!done) return false;
  for (const run of runs) {
    for (const tab of allTabs().filter((one) => isShowing(one, run))) {
      if (resultOf(tab.id) === run) removeTab(tab);
      else changeTab(tab.id, { shown: null, view: 'setup' });
    }
    closeRun(run);
  }
  undoable(t('Đã xóa {count} lần chạy', { count: runs.length }), () =>
    attempt(t('Chưa hoàn tác được'), () => call('run.restore', { runs })),
  );
  return true;
}
