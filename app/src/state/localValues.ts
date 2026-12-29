import { useEffect } from 'react';
import { create } from 'zustand';
import type { JsonValue, LocalValue } from '@/engine/api';
import { call, currentWorkspace } from '@/engine/client';
import { onEngine } from './events';

const NONE: LocalValue[] = [];

const useCache = create<{ lists: Record<string, LocalValue[]>; version: number }>(() => ({
  lists: {},
  version: 0,
}));

const refresh = () => useCache.setState(({ version }) => ({ version: version + 1 }));
onEngine('valuesChanged', refresh);
onEngine('resync', refresh);

/** This machine's own values in a collection, an environment or `globals`. */
export function useLocalValues(scope: string): LocalValue[] {
  return useAllLocalValues([scope])(scope);
}

/** Like `useLocalValues`, for several places. Returns a function taking the holder's ID. */
export function useAllLocalValues(scopes: string[]): (scope: string) => LocalValue[] {
  const wanted = JSON.stringify(scopes);
  const workspace = currentWorkspace();
  const version = useCache((state) => state.version);
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new `version` means read again
  useEffect(() => {
    for (const scope of JSON.parse(wanted) as string[]) {
      const key = `${workspace} ${scope}`;
      call('variables.local', { scope })
        .then((list) => useCache.setState(({ lists }) => ({ lists: { ...lists, [key]: list } })))
        .catch(() => {});
    }
  }, [wanted, workspace, version]);
  const lists = useCache((state) => state.lists);
  return (scope) => lists[`${workspace} ${scope}`] ?? NONE;
}

/** Any value as text, as when substituted into a request. */
export function valueText(value: JsonValue | null): string {
  if (value === null) return '';
  return typeof value === 'string' ? value : JSON.stringify(value);
}
