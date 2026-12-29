import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { undoable } from '@/features/parts/undo';
import { t } from '@/i18n';
import { allTabs, removeTab } from '@/state/tabs';
import { toast } from '@/ui/toast';
import { closeRun, useRuns } from '../runs';
import { changeTab, isShowing, resultOf } from '../tab';

/** Deletes with undo, without asking. A running one is left alone. */
export async function removeRuns(chosen: number[]): Promise<boolean> {
  const { active } = useRuns.getState();
  const runs = chosen.filter((run) => !active.some(({ id }) => id === run));
  if (!runs.length) {
    toast(t('This run is still going. Stop it before deleting.'));
    return false;
  }
  const done = await attempt(t("Couldn't delete the run"), async () => {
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
  undoable(t('{count} {count:run|runs} deleted', { count: runs.length }), () =>
    attempt(t("Couldn't undo"), () => call('run.restore', { runs })),
  );
  return true;
}
