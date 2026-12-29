import { create } from 'zustand';
import type { IntroSettings } from '@/engine/api';
import { changeSettings, useSettings } from '@/state/settings';

export const STEPS = 3;

/**
 * The step shown when the user reopens the introduction, `null` otherwise. The first time the step lives in
 * settings, so closing midway can resume.
 */
export const useReplay = create<{ step: number | null }>(() => ({ step: null }));

/**
 * What must survive a redraw, since changing language redraws from scratch: whether the name-to-mark
 * animation was seen, and which choice group has focus (`-1` for none).
 */
export const kept = { greeted: false, choosing: -1 };

export function replayIntro(): void {
  kept.greeted = false;
  useReplay.setState({ step: 1 });
}

export function changeIntro(change: Partial<IntroSettings>): void {
  changeSettings({ intro: { ...useSettings.getState().intro, ...change } });
}

export function useStep(): number {
  const replayed = useReplay((state) => state.step);
  const first = useSettings((settings) => settings.intro?.step);
  return replayed ?? (first || 1);
}

export function goTo(step: number): void {
  kept.choosing = -1;
  if (useReplay.getState().step === null) changeIntro({ step });
  else useReplay.setState({ step });
}

/** Skipped or finished. `isNew` is a newcomer, still owed an offer of a tour. */
export function finishIntro(isNew: boolean): void {
  changeIntro({ done: true, tourDue: isNew });
}

export function closeIntro(): void {
  useReplay.setState({ step: null });
  // Replaying owes nothing, even when opened from the menu before the first run finished.
  if (useSettings.getState().intro?.done === false) finishIntro(true);
}
