import { create } from 'zustand';
import type { IntroSettings } from '@/engine/api';
import { changeSettings, useSettings } from '@/state/settings';

export const STEPS = 3;

/**
 * Bước đang đứng khi người dùng tự mở lại phần giới thiệu, `null` là không. Lần đầu thì bước nằm trong
 * cài đặt để tắt giữa chừng còn vào lại được.
 */
export const useReplay = create<{ step: number | null }>(() => ({ step: null }));

/**
 * Những gì phải qua được một lần vẽ lại, vì đổi ngôn ngữ là vẽ lại từ đầu: đã xem tên biến thành dấu
 * chưa, và con trỏ đang ở nhóm lựa chọn thứ mấy (`-1` là không ở nhóm nào).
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

/** Bỏ qua hoặc đi hết. `isNew` là người vừa làm quen, còn nợ một lời mời dạo một vòng. */
export function finishIntro(isNew: boolean): void {
  changeIntro({ done: true, tourDue: isNew });
}

export function closeIntro(): void {
  useReplay.setState({ step: null });
  // Xem lại thì không còn nợ gì, kể cả khi mở từ thanh menu trong lúc lần đầu chưa đi hết.
  if (useSettings.getState().intro?.done === false) finishIntro(true);
}
