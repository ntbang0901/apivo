import { useMemo } from 'react';
import { amendItem, docOf, useDocs } from './docs';
import { useTabs } from './tabs';
import { nodeOf, pathTo, useTree } from './tree';

/** The collection holding this item. An unsaved request goes by where it takes variables. */
export function collectionOf(id: string): string | null {
  const place = nodeOf(id) ? id : docOf(id)?.parent;
  const root = place ? pathTo(place)[0] : undefined;
  return root?.kind === 'collection' ? root.id : null;
}

/** The collection of the tab being worked in. */
export function useActiveCollection(): string | null {
  const id = useTabs(({ active }) => (active?.type === 'item' ? active.id : null));
  const parent = useDocs(({ docs }) => (id ? docs[id]?.parent : null));
  const nodes = useTree((state) => state.nodes);
  // biome-ignore lint/correctness/useExhaustiveDependencies: `collectionOf` reads these two stores directly
  return useMemo(() => (id ? collectionOf(id) : null), [id, parent, nodes]);
}

type Nodes = ReturnType<typeof useTree.getState>['nodes'];

/** Environments pinned to the collection, the first being default. Deleted ones are skipped. */
export const pinsOf = (
  collection: string | null,
  nodes: Nodes = useTree.getState().nodes,
): string[] =>
  (collection ? (nodes[collection]?.environments ?? []) : []).filter((id) => nodes[id]);

export function usePins(collection: string | null): string[] {
  const nodes = useTree((state) => state.nodes);
  return useMemo(() => pinsOf(collection, nodes), [collection, nodes]);
}

/** Writes straight into the collection's file, since the user is on another item while pinning. */
const setPins = (collection: string, change: (pins: string[]) => string[]): Promise<void> =>
  amendItem<'collection'>(collection, (doc) => ({
    ...doc,
    environments: [...new Set(change(doc.environments))],
  }));

export const pin = (collection: string, id: string) => setPins(collection, (pins) => [...pins, id]);
export const unpin = (collection: string, id: string) =>
  setPins(collection, (pins) => pins.filter((one) => one !== id));
export const makeDefault = (collection: string, id: string) =>
  setPins(collection, (pins) => [id, ...pins]);

/** The active environment then those it takes variables from. Earlier ones override later ones. */
export function chainOf(id: string | null, nodes: Nodes = useTree.getState().nodes): string[] {
  const chain: string[] = [];
  for (let at = id; at && nodes[at] && !chain.includes(at); at = nodes[at]?.extends ?? null) {
    chain.push(at);
  }
  return chain;
}
