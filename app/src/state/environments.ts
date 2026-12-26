import { useEffect } from 'react';
import { create } from 'zustand';
import type { EnvironmentDoc } from '@/engine/api';
import { call, currentWorkspace } from '@/engine/client';
import { docOf, useDoc } from './docs';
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
