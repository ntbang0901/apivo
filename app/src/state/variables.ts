import { useEffect } from 'react';
import { create } from 'zustand';
import type { VisibleVariable } from '@/engine/api';
import { call, currentWorkspace } from '@/engine/client';
import { t } from '@/i18n';
import { onEngine } from './events';
import { recall, remember, useMemory } from './memory';
import { nameOf, nodeOf, pathTo, useTree } from './tree';
import { VAULT, vaultItemOf, vaultVariable } from './vault';

const KEY = 'environment';
const NONE: VisibleVariable[] = [];

export function activeEnvironment(): string | null {
  const id = recall<string | null>(KEY, null);
  return nodeOf(id) ? id : null;
}

export function useActiveEnvironment(): string | null {
  const [id] = useMemory<string | null>(KEY, null);
  return useTree((state) => (id && state.nodes[id] ? id : null));
}

/** Chọn "không dùng môi trường nào" cũng là đã chọn, nên được ghi khác với chưa chọn bao giờ. */
export function chooseEnvironment(id: string | null): void {
  remember(KEY, id ?? '');
}

export const hasChosenEnvironment = (): boolean => recall<string | null>(KEY, null) !== null;

const useCache = create<{ lists: Record<string, VisibleVariable[]>; version: number }>(() => ({
  lists: {},
  version: 0,
}));

const refresh = () => useCache.setState(({ version }) => ({ version: version + 1 }));
onEngine('valuesChanged', refresh);
onEngine('vaultChanged', refresh);
onEngine('itemsChanged', refresh);
onEngine('resync', refresh);

/**
 * Các biến dùng được ở một chỗ trong cây, nơi được ưu tiên hơn đứng trước. `place` là ID bất kỳ
 * nằm trong collection đang soạn. Thiếu `chosen` thì tính theo môi trường đang dùng.
 */
export function useVariables(place: string | null, chosen?: string | null): VisibleVariable[] {
  const active = useActiveEnvironment();
  const environment = chosen === undefined ? active : chosen;
  const root = useTree(({ nodes }) => (place ? (pathTo(place, nodes)[0]?.id ?? null) : null));
  const key = `${currentWorkspace()} ${root ?? ''} ${environment ?? ''}`;
  const version = useCache((state) => state.version);
  // biome-ignore lint/correctness/useExhaustiveDependencies: `version` đổi nghĩa là phải đọc lại
  useEffect(() => {
    const params = {
      ...(root ? { item: root } : {}),
      ...(environment ? { environment } : {}),
    };
    call('variables.visible', params)
      .then((list) => useCache.setState(({ lists }) => ({ lists: { ...lists, [key]: list } })))
      .catch(() => {});
  }, [key, root, environment, version]);
  return useCache((state) => state.lists[key]) ?? NONE;
}

/** Tên nơi giữ biến, để hiện cho người dùng. */
export const originOf = ({ scope, scopeName }: VisibleVariable): string =>
  scope === VAULT ? t('Két') : nameOf({ id: scope, name: scopeName });

/** Biến sẽ thật sự được dùng khi viết `{{name}}`. */
export function findVariable(list: VisibleVariable[], name: string): VisibleVariable | undefined {
  const item = vaultItemOf(name);
  const wanted = item === null ? name : vaultVariable(item);
  return list.find((variable) => variable.name === wanted && !variable.shadowed);
}
