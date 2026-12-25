import { useCallback } from 'react';
import { create } from 'zustand';
import type { JsonValue, States } from '@/engine/api';
import { call } from '@/engine/client';
import { writeLater } from './later';

type Scope = keyof States;

/** Những gì giao diện cần nhớ qua các lần mở app: tab, cỡ khung, mục đang mở trong cây. */
const useStates = create<States>(() => ({ app: {}, workspace: {} }));

const SAVE_DELAY = 300;

export function fillMemory(states: States): void {
  useStates.setState(states, true);
}

export function recall<T>(key: string, initial: T, scope: Scope = 'workspace'): T {
  return (useStates.getState()[scope][key] as T | undefined) ?? initial;
}

export function remember(key: string, value: unknown, scope: Scope = 'workspace'): void {
  useStates.setState((states) => ({
    [scope]: { ...states[scope], [key]: value as JsonValue },
  }));
  // Mất trạng thái giao diện không đáng để làm phiền người dùng, nên lỗi khi ghi được bỏ qua.
  writeLater(`${scope} ${key}`, SAVE_DELAY, () => {
    const saved = useStates.getState()[scope][key];
    return call('state.set', { key, value: saved ?? null, app: scope === 'app' });
  });
}

/** Những giá trị có khóa được chọn, để cất đi rồi trả lại. */
export function recallAll(scope: Scope, picks: (key: string) => boolean): Record<string, unknown> {
  const all = Object.entries(useStates.getState()[scope]);
  return Object.fromEntries(all.filter(([key]) => picks(key)));
}

export function restoreAll(scope: Scope, values: Record<string, unknown>): void {
  for (const [key, value] of Object.entries(values)) remember(key, value, scope);
}

/** Như `useState`, nhưng giá trị còn nguyên khi mở lại app. */
export function useMemory<T>(
  key: string,
  initial: T,
  scope: Scope = 'workspace',
): [T, (next: T | ((old: T) => T)) => void] {
  const value = useStates((states) => states[scope][key] as T | undefined) ?? initial;
  const change = useCallback(
    (next: T | ((old: T) => T)) => {
      const old = recall(key, initial, scope);
      remember(key, typeof next === 'function' ? (next as (old: T) => T)(old) : next, scope);
    },
    [key, initial, scope],
  );
  return [value, change];
}
