import { create } from 'zustand';
import { leaveFocusMode } from '@/shell/layout';
import { docOf } from '@/state/docs';
import { openScratch, useSession } from '@/state/session';
import { useSettings } from '@/state/settings';
import { activeItem, openNewRequest, whenTabsReady } from '@/state/tabs';
import { isItem } from '@/state/tree';
import { changeIntro, useReplay } from '../state';
import { STOPS } from './stops';

/** Điểm đang chỉ và chiều đang đi, `null` là không dạo. */
export const useTour = create<{ at: number | null; step: 1 | -1 }>(() => ({ at: null, step: 1 }));

export const endTour = (): void => useTour.setState({ at: null });

/** Đi tới điểm liền kề. Đi quá điểm cuối hay trước điểm đầu là xong. */
export function move(step: 1 | -1): void {
  useTour.setState(({ at }) => {
    const next = at === null ? null : at + step;
    return { at: next !== null && next >= 0 && next < STOPS.length ? next : null, step };
  });
}

/** Dạo trên màn hình thật, nên cần một workspace và một mục có địa chỉ đang mở. */
export async function startTour(): Promise<void> {
  if (useSession.getState().phase !== 'open' && !(await openScratch())) return;
  await whenTabsReady();
  useReplay.setState({ step: null });
  leaveFocusMode();
  const id = activeItem();
  const kind = id ? docOf(id)?.doc.kind : undefined;
  if (!kind || !isItem(kind)) openNewRequest();
  useTour.setState({ at: 0, step: 1 });
  // Đã tự dạo rồi thì không mời nữa.
  if (useSettings.getState().intro?.tourDue) changeIntro({ tourDue: false });
}
