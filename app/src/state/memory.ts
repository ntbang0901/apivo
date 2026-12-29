import { useCallback } from 'react';
import { create } from 'zustand';
import type { JsonValue, States } from '@/engine/api';
import { call } from '@/engine/client';
import { writeLater } from './later';
import { readOwn, writeOwn } from './own';

type Scope = keyof States;

/** What the interface remembers across launches: tabs, panel sizes, sections open in the tree. */
const useStates = create<States>(() => ({ app: {}, workspace: {} }));

const SAVE_DELAY = 300;

/** The workspace holding the states in `states.workspace`. */
let place: string | null = null;

/** This window's own state beats the one another window wrote last. */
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
  // Losing interface state is not worth bothering the user, so write errors are ignored.
  writeLater(`${scope} ${key}`, SAVE_DELAY, () => {
    const saved = useStates.getState()[scope][key];
    return call('state.set', { key, value: saved ?? null, app: scope === 'app' });
  });
}

/** The values under the chosen keys, to put away and give back. */
export function recallAll(scope: Scope, picks: (key: string) => boolean): Record<string, unknown> {
  const all = Object.entries(useStates.getState()[scope]);
  return Object.fromEntries(all.filter(([key]) => picks(key)));
}

export function restoreAll(scope: Scope, values: Record<string, unknown>): void {
  for (const [key, value] of Object.entries(values)) remember(key, value, scope);
}

/** Like `useState`, but the value survives reopening the app. */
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
