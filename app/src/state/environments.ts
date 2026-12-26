import { useEffect, useMemo } from 'react';
import { create } from 'zustand';
import type { EnvironmentDoc } from '@/engine/api';
import { call, currentWorkspace } from '@/engine/client';
import { docOf, useDoc, useDocs } from './docs';
import { onEngine } from './events';

/** Nội dung của các môi trường không mở trong tab nào. */
const useCache = create<{ docs: Record<string, EnvironmentDoc>; version: number }>(() => ({
  docs: {},
  version: 0,
}));

const refresh = () => useCache.setState(({ version }) => ({ version: version + 1 }));
onEngine('itemsChanged', refresh);
onEngine('resync', refresh);

/** Bản đang sửa nếu môi trường đang mở, không thì bản trong file. `null` khi không đọc được. */
export async function readEnvironment(id: string): Promise<EnvironmentDoc | null> {
  const doc = docOf(id)?.doc ?? (await call('item.read', { id }).catch(() => null))?.doc;
  return doc?.kind === 'environment' ? doc : null;
}

/** Như `useEnvironment`, cho nhiều môi trường. Cái chưa đọc xong hoặc không đọc được thì vắng mặt. */
export function useEnvironments(ids: string[]): Record<string, EnvironmentDoc> {
  const wanted = JSON.stringify(ids);
  const version = useCache((state) => state.version);
  const workspace = currentWorkspace();
  // biome-ignore lint/correctness/useExhaustiveDependencies: `version` đổi nghĩa là phải đọc lại
  useEffect(() => {
    const read = async (id: string) => [`${workspace} ${id}`, await readEnvironment(id)] as const;
    void Promise.all((JSON.parse(wanted) as string[]).map(read)).then((list) => {
      const found = Object.fromEntries(list.flatMap(([key, doc]) => (doc ? [[key, doc]] : [])));
      useCache.setState(({ docs }) => ({ docs: { ...docs, ...found } }));
    });
  }, [wanted, workspace, version]);
  const kept = useCache((state) => state.docs);
  const open = useDocs((state) => state.docs);
  return useMemo(() => {
    const found: Record<string, EnvironmentDoc> = {};
    for (const id of JSON.parse(wanted) as string[]) {
      const own = open[id]?.doc;
      const doc = own?.kind === 'environment' ? own : kept[`${workspace} ${id}`];
      if (doc) found[id] = doc;
    }
    return found;
  }, [wanted, workspace, kept, open]);
}

export function useEnvironment(id: string | null): EnvironmentDoc | null {
  const open = useDoc<'environment'>(id ?? '');
  const key = `${currentWorkspace()} ${id}`;
  const version = useCache((state) => state.version);
  // biome-ignore lint/correctness/useExhaustiveDependencies: `version` đổi nghĩa là phải đọc lại
  useEffect(() => {
    if (!id) return;
    void readEnvironment(id).then(
      (doc) => doc && useCache.setState(({ docs }) => ({ docs: { ...docs, [key]: doc } })),
    );
  }, [id, key, version]);
  const kept = useCache((state) => state.docs[key]);
  return id ? (open ?? kept ?? null) : null;
}
