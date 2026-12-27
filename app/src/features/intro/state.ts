import { create } from 'zustand';
import type { IntroSettings } from '@/engine/api';
import { changeSettings, useSettings } from '@/state/settings';

export const STEPS = 3;

/**
 * Bước đang đứng khi người dùng tự mở lại phần giới thiệu, `null` là không. Lần đầu thì bước nằm trong
 * cài đặt để tắt giữa chừng còn vào lại được.
 */
export const useReplay = create<{ step: number | null }>(() => ({ step: null }));

export const replayIntro = (): void => useReplay.setState({ step: 1 });

export function changeIntro(change: Partial<IntroSettings>): void {
  changeSettings({ intro: { ...useSettings.getState().intro, ...change } });
}

export function useStep(): number {
  const replayed = useReplay((state) => state.step);
  const first = useSettings((settings) => settings.intro?.step);
  return replayed ?? (first || 1);
}

export function goTo(step: number): void {
  if (useReplay.getState().step === null) changeIntro({ step });
  else useReplay.setState({ step });
}

/** Bỏ qua hoặc đi hết. `isNew` là người vừa làm quen, còn nợ một lời mời dạo một vòng. */
export function finishIntro(isNew: boolean): void {
  changeIntro({ done: true, tourDue: isNew });
}

export function closeIntro(): void {
  if (useReplay.getState().step === null) finishIntro(true);
  else useReplay.setState({ step: null });
}
