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

/** Giá trị riêng của máy này trong một collection, một môi trường hoặc `globals`. */
export function useLocalValues(scope: string): LocalValue[] {
  return useAllLocalValues([scope])(scope);
}

/** Như `useLocalValues`, cho nhiều nơi. Trả về hàm nhận ID của nơi giữ biến. */
export function useAllLocalValues(scopes: string[]): (scope: string) => LocalValue[] {
  const wanted = JSON.stringify(scopes);
  const workspace = currentWorkspace();
  const version = useCache((state) => state.version);
  // biome-ignore lint/correctness/useExhaustiveDependencies: `version` đổi nghĩa là phải đọc lại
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

/** Giá trị bất kỳ dưới dạng chữ, như khi nó được thay vào request. */
export function valueText(value: JsonValue | null): string {
  if (value === null) return '';
  return typeof value === 'string' ? value : JSON.stringify(value);
}
