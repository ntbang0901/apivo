import { useCallback } from 'react';
import { create } from 'zustand';
import type { JsonValue, States } from '@/engine/api';
import { call } from '@/engine/client';
import { writeLater } from './later';
import { readOwn, writeOwn } from './own';

type Scope = keyof States;

/** Những gì giao diện cần nhớ qua các lần mở app: tab, cỡ khung, mục đang mở trong cây. */
const useStates = create<States>(() => ({ app: {}, workspace: {} }));

const SAVE_DELAY = 300;

/** Workspace đang giữ các trạng thái trong `states.workspace`. */
let place: string | null = null;

/** Trạng thái riêng của cửa sổ này thắng trạng thái mà cửa sổ khác ghi sau cùng. */
export function fillMemory(states: States, workspace: string | null = null): void {
  place = workspace;
  const own = workspace ? JSON.parse(readOwn(`state ${workspace}`) ?? '{}') : {};
  useStates.setState({ app: states.app, workspace: { ...states.workspace, ...own } }, true);
}

function rememberHere(key: string, value: JsonValue): void {
  if (!place) return;
  const name = `state ${place}`;
  writeOwn(name, JSON.stringify({ ...JSON.parse(readOwn(name) ?? '{}'), [key]: value }));
}

export function recall<T>(key: string, initial: T, scope: Scope = 'workspace'): T {
  return (useStates.getState()[scope][key] as T | undefined) ?? initial;
}

export function remember(key: string, value: unknown, scope: Scope = 'workspace'): void {
  useStates.setState((states) => ({
    [scope]: { ...states[scope], [key]: value as JsonValue },
  }));
  if (scope === 'workspace') rememberHere(key, value as JsonValue);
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
