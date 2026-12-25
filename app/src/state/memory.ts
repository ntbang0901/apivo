import { useCallback } from 'react';
import { create } from 'zustand';
import type { JsonValue, States } from '@/engine/api';
import { call } from '@/engine/client';

type Scope = keyof States;

/** Những gì giao diện cần nhớ qua các lần mở app: tab, cỡ khung, mục đang mở trong cây. */
const useStates = create<States>(() => ({ app: {}, workspace: {} }));

const SAVE_DELAY = 300;
const waiting = new Map<string, ReturnType<typeof setTimeout>>();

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
  const place = `${scope} ${key}`;
  clearTimeout(waiting.get(place));
  const save = () => {
    waiting.delete(place);
    const saved = useStates.getState()[scope][key];
    // Mất trạng thái giao diện không đáng để làm phiền người dùng bằng một thông báo lỗi.
    call('state.set', { key, value: saved ?? null, app: scope === 'app' }).catch(() => {});
  };
  waiting.set(place, setTimeout(save, SAVE_DELAY));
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
