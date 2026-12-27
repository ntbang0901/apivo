import { useEffect } from 'react';
import { useSession } from '@/state/session';
import { useSettings } from '@/state/settings';
import { useKnown } from '@/state/workspaces';
import { openDialog } from '@/ui/dialogs';
import { Intro } from './Intro';
import { changeIntro, finishIntro, useReplay } from './state';
import { useTourInvite } from './tour/invite';
import { Tour } from './tour/Tour';

/**
 * Mở phần giới thiệu khi máy này chưa từng mở app hoặc khi người dùng muốn xem lại, và giữ vòng dạo quanh
 * app.
 */
export function IntroHost() {
  const phase = useSession((state) => state.phase);
  const known = useKnown((state) => state.list.length);
  const isPending = useSettings((settings) => settings.intro?.done === false);
  const isReplaying = useReplay((state) => state.step !== null);
  const isFirstRun = isPending && phase === 'welcome' && known === 0;
  // Đã có workspace thì không chặn ai, kể cả người vừa đi từ phần giới thiệu vào app.
  const isUsed = phase === 'open' || (phase === 'welcome' && known > 0);
  const isShown = isFirstRun || isReplaying;
  useTourInvite();

  useEffect(() => {
    if (isFirstRun && useSettings.getState().intro.step === 0) changeIntro({ step: 1 });
  }, [isFirstRun]);
  useEffect(() => {
    if (isPending && isUsed) finishIntro(useSettings.getState().intro.step > 0);
  }, [isPending, isUsed]);
  useEffect(() => {
    // Vừa tạo hay mở workspace từ phần giới thiệu là đã đi xong, đứng lại thì nó che mất chỗ vừa mở.
    if (phase === 'starting') useReplay.setState({ step: null });
  }, [phase]);
  useEffect(() => {
    if (!isShown) return;
    let close = () => {};
    void openDialog((done) => {
      close = done;
      return <Intro />;
    });
    return () => close();
  }, [isShown]);
  return <Tour />;
}
