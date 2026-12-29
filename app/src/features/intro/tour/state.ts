import { create } from 'zustand';
import { leaveFocusMode } from '@/shell/layout';
import { docOf } from '@/state/docs';
import { openScratch, useSession } from '@/state/session';
import { useSettings } from '@/state/settings';
import { activeItem, openNewRequest, whenTabsReady } from '@/state/tabs';
import { isItem } from '@/state/tree';
import { changeIntro, useReplay } from '../state';
import { STOPS } from './stops';

/** The stop shown and the direction, `null` when not touring. */
export const useTour = create<{ at: number | null; step: 1 | -1 }>(() => ({ at: null, step: 1 }));

export const endTour = (): void => useTour.setState({ at: null });

/** Goes to the adjacent stop. Past the last or before the first ends the tour. */
export function move(step: 1 | -1): void {
  useTour.setState(({ at }) => {
    const next = at === null ? null : at + step;
    return { at: next !== null && next >= 0 && next < STOPS.length ? next : null, step };
  });
}

/** The tour runs on the real screen, so it needs a workspace and an item with an address open. */
export async function startTour(): Promise<void> {
  if (useSession.getState().phase !== 'open' && !(await openScratch())) return;
  await whenTabsReady();
  useReplay.setState({ step: null });
  leaveFocusMode();
  const id = activeItem();
  const kind = id ? docOf(id)?.doc.kind : undefined;
  if (!kind || !isItem(kind)) openNewRequest();
  useTour.setState({ at: 0, step: 1 });
  // Having taken the tour, it is not offered again.
  if (useSettings.getState().intro?.tourDue) changeIntro({ tourDue: false });
}
