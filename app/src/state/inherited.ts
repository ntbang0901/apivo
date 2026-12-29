import { useEffect } from 'react';
import { create } from 'zustand';
import type { AuthDoc, Field, ParentLevel, SendSettings } from '@/engine/api';
import { call, currentWorkspace } from '@/engine/client';
import { useDocs } from './docs';
import { onEngine } from './events';
import { useSettings } from './settings';
import { useTree } from './tree';

const NONE: ParentLevel[] = [];

const useCache = create<{ levels: Record<string, ParentLevel[]>; version: number }>(() => ({
  levels: {},
  version: 0,
}));

const refresh = () => useCache.setState(({ version }) => ({ version: version + 1 }));
onEngine('itemsChanged', refresh);
onEngine('resync', refresh);

/** The folder or collection holding this item. `null` when it stands alone or is a collection. */
export function useParent(id: string): string | null {
  const drafted = useDocs(({ docs }) => docs[id]?.parent ?? null);
  return useTree(({ nodes }) => {
    const parent = nodes[id] ? nodes[id].parent : drafted;
    return parent && nodes[parent] ? parent : null;
  });
}

/** The levels whose headers, authorization, scripts and settings this item gets. Nearest first. */
export function useLevels(id: string): ParentLevel[] {
  const parent = useParent(id);
  const key = `${currentWorkspace()} ${parent}`;
  const version = useCache((state) => state.version);
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new `version` means read again
  useEffect(() => {
    if (!parent) return;
    call('item.lineage', { id: parent })
      .then((list) => useCache.setState(({ levels }) => ({ levels: { ...levels, [key]: list } })))
      .catch(() => {});
  }, [parent, key, version]);
  return useCache((state) => state.levels[key]) ?? NONE;
}

export interface Inherited<T> {
  value: T;
  from: ParentLevel;
}

export function inheritedAuth(levels: ParentLevel[]): Inherited<AuthDoc> | null {
  const from = levels.find(({ auth }) => auth !== null);
  return from?.auth ? { value: from.auth, from } : null;
}

/** Headers inherited from parents. A lower level writing the same name replaces them. */
export function inheritedHeaders(levels: ParentLevel[], own: Field[]): Inherited<Field>[] {
  const taken = new Set(own.map(({ name }) => name.trim().toLowerCase()));
  const found: Inherited<Field>[] = [];
  for (const from of levels) {
    const names = from.headers.map(({ name }) => name.trim().toLowerCase());
    from.headers.forEach((value, index) => {
      if (value.enabled && !taken.has(names[index] ?? '')) found.push({ value, from });
    });
    for (const name of names) taken.add(name);
  }
  return found;
}

type SettingKey = keyof SendSettings;

/** The value used when the item sets none, and which level set it. `from: null` is the global setting. */
export function inheritedSetting<K extends SettingKey>(
  levels: ParentLevel[],
  app: SendSettings,
  key: K,
): { value: SendSettings[K]; from: ParentLevel | null } {
  const isSet = (value: SendSettings[K]) =>
    value !== null && !(Array.isArray(value) && !value.length);
  const from = levels.find(({ settings }) => isSet(settings[key])) ?? null;
  return { value: (from?.settings ?? app)[key], from };
}

export const useAppSend = () => useSettings((settings) => settings.send);
