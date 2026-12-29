import { create } from 'zustand';
import type { SendReport } from '@/engine/api';
import { t } from '@/i18n';
import { keepApart } from '@/state/apart';
import { clearReport, showReport, useSends } from '@/state/send';
import { undoable } from '../parts/undo';

/**
 * The request just had its response cleared. Showing the previous send at once would be like not clearing.
 */
export const useCleared = create<Record<string, true>>(() => ({}));
keepApart(useCleared.getState, (all) => useCleared.setState(all, true));

useSends.subscribe(({ reports }) => {
  const cleared = Object.entries(useCleared.getState());
  const left = cleared.filter(([id]) => !reports[id]);
  if (left.length < cleared.length) useCleared.setState(Object.fromEntries(left), true);
});

/** Puts away the result shown. History keeps the send. */
export function clearResponse(id: string, report: SendReport): void {
  clearReport(id);
  useCleared.setState({ [id]: true });
  undoable(t('Response cleared'), () => {
    // If sent again, the new result stays; do not overwrite it.
    if (!useSends.getState().reports[id]) showReport(id, report);
  });
}
