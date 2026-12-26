import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { undoable } from '@/features/parts/undo';
import { t } from '@/i18n';
import { allTabs, removeTab } from '@/state/tabs';
import { toast } from '@/ui/toast';
import { closeRun, useRuns } from '../runs';
import { changeTab, isShowing, resultOf } from '../tab';

/** Xóa rồi cho hoàn tác, không hỏi lại. Lần đang chạy thì để yên. */
export async function removeRuns(chosen: number[]): Promise<boolean> {
  const { active } = useRuns.getState();
  const runs = chosen.filter((run) => !active.some(({ id }) => id === run));
  if (!runs.length) {
    toast(t('Lần chạy này chưa xong, hãy dừng nó rồi mới xóa'));
    return false;
  }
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
