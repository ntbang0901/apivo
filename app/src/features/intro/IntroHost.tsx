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
 * Opens the introduction when this machine never opened the app or the user wants to see it again, and keeps
 * the tour of the app.
 */
export function IntroHost() {
  const phase = useSession((state) => state.phase);
  const known = useKnown((state) => state.list.length);
  const isPending = useSettings((settings) => settings.intro?.done === false);
  const isReplaying = useReplay((state) => state.step !== null);
  const isFirstRun = isPending && phase === 'welcome' && known === 0;
  // With a workspace already open nobody is blocked, including those who just came from the introduction.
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
    // Once a workspace is created or opened from the introduction it is finished; staying would cover what
    // was just opened.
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
