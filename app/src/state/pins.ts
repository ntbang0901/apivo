import { useMemo } from 'react';
import { amendItem, docOf, useDocs } from './docs';
import { useTabs } from './tabs';
import { nodeOf, pathTo, useTree } from './tree';

/** Collection chứa phần tử này. Request chưa lưu thì theo nơi nó lấy biến. */
export function collectionOf(id: string): string | null {
  const place = nodeOf(id) ? id : docOf(id)?.parent;
  const root = place ? pathTo(place)[0] : undefined;
  return root?.kind === 'collection' ? root.id : null;
}

/** Collection của tab đang làm việc. */
export function useActiveCollection(): string | null {
  const id = useTabs(({ active }) => (active?.type === 'item' ? active.id : null));
  const parent = useDocs(({ docs }) => (id ? docs[id]?.parent : null));
  const nodes = useTree((state) => state.nodes);
  // biome-ignore lint/correctness/useExhaustiveDependencies: `collectionOf` đọc thẳng hai kho này
  return useMemo(() => (id ? collectionOf(id) : null), [id, parent, nodes]);
}

type Nodes = ReturnType<typeof useTree.getState>['nodes'];

/** Các môi trường được ghim vào collection, cái đầu là mặc định. Cái đã bị xóa thì bỏ qua. */
export const pinsOf = (
  collection: string | null,
  nodes: Nodes = useTree.getState().nodes,
): string[] =>
  (collection ? (nodes[collection]?.environments ?? []) : []).filter((id) => nodes[id]);

export function usePins(collection: string | null): string[] {
  const nodes = useTree((state) => state.nodes);
  return useMemo(() => pinsOf(collection, nodes), [collection, nodes]);
}

/** Ghi thẳng vào file của collection, vì người dùng đang đứng ở một phần tử khác khi ghim. */
export const setPins = (collection: string, change: (pins: string[]) => string[]): Promise<void> =>
  amendItem<'collection'>(collection, (doc) => ({
    ...doc,
    environments: [...new Set(change(doc.environments))],
  }));

export const pin = (collection: string, id: string) => setPins(collection, (pins) => [...pins, id]);
export const unpin = (collection: string, id: string) =>
  setPins(collection, (pins) => pins.filter((one) => one !== id));
export const makeDefault = (collection: string, id: string) =>
  setPins(collection, (pins) => [id, ...pins]);

/** Môi trường đang bật rồi tới những môi trường nó lấy thêm biến. Nơi đứng trước đè nơi đứng sau. */
export function chainOf(id: string | null, nodes: Nodes = useTree.getState().nodes): string[] {
  const chain: string[] = [];
  for (let at = id; at && nodes[at] && !chain.includes(at); at = nodes[at]?.extends ?? null) {
    chain.push(at);
  }
  return chain;
}
