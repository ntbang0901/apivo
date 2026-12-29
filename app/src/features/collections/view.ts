import { useMemo } from 'react';
import { create } from 'zustand';
import type { TreeNode } from '@/engine/api';
import { docOf } from '@/state/docs';
import { isDraft } from '@/state/drafts';
import { recall, remember, useMemory } from '@/state/memory';
import { setPicked } from '@/state/picked';
import { useSession } from '@/state/session';
import { useSidebarQuery } from '@/state/sidebarQuery';
import { useTabs } from '@/state/tabs';
import { everythingIn, nodeOf, pathTo, useTree, whenTree } from '@/state/tree';
import { type Filter, isFiltering, NO_FILTER } from './filter';
import { DRAFTS, type RootOrder } from './rows';

const OPEN = 'open items';
/** The Drafts group starts open, so only closing it needs remembering. */
const DRAFTS_CLOSED = 'drafts closed';
const STARRED = 'starred collections';
const ORDER = 'collection order';
const RECENT = 'recent collections';
const NONE: string[] = [];

interface TreeViewState {
  /** Keys of the selected rows. */
  selected: string[];
  /** The row arrow keys move from. */
  cursor: string | null;
  /** The other end of a Shift selection. */
  anchor: string | null;
  /** Key of the row being renamed. */
  renaming: string | null;
  filter: Filter;
}

const NOTHING: TreeViewState = {
  selected: [],
  cursor: null,
  anchor: null,
  renaming: null,
  filter: NO_FILTER,
};

/** The tree's selected row, renaming row and filter. */
export const useTreeView = create<TreeViewState>(() => NOTHING);

useTreeView.subscribe(({ selected }) => setPicked(selected));

// Other sidebar sections filter with the same box.
useTreeView.subscribe(({ filter: { query } }) => {
  if (useSidebarQuery.getState().query !== query) useSidebarQuery.setState({ query });
});

useSession.subscribe(({ workspace }, before) => {
  if (workspace?.id !== before.workspace?.id) useTreeView.setState(NOTHING);
});

export function useOpenItems(): Set<string> {
  const [ids] = useMemory<string[]>(OPEN, NONE);
  const [isClosed] = useMemory(DRAFTS_CLOSED, false);
  return useMemo(() => new Set(isClosed ? ids : [...ids, DRAFTS]), [ids, isClosed]);
}

export function setOpen(ids: string[], open: boolean): void {
  if (ids.includes(DRAFTS)) remember(DRAFTS_CLOSED, !open);
  const now = new Set(recall<string[]>(OPEN, NONE));
  for (const id of ids) {
    if (open) now.add(id);
    else now.delete(id);
  }
  const { nodes } = useTree.getState();
  // A draft with examples can expand too, and drafts are not in the tree.
  remember(
    OPEN,
    [...now].filter((id) => nodes[id] || docOf(id)),
  );
}

export function openEverything(): void {
  const all = useTree.getState().collections.flatMap((id) => everythingIn(id));
  const canOpen = ({ children, examples }: TreeNode) => children.length > 0 || examples.length > 0;
  setOpen([DRAFTS, ...all.filter(canOpen).map(({ id }) => id)], true);
}

export function closeEverything(): void {
  setOpen([DRAFTS, ...Object.keys(useTree.getState().nodes)], false);
}

export function select(keys: string[], cursor = keys.at(-1) ?? null): void {
  useTreeView.setState({ selected: keys, cursor, anchor: cursor });
}

export function setFilter(change: Partial<Filter>): void {
  useTreeView.setState(({ filter }) => ({ filter: { ...filter, ...change } }));
}

/** Expands the levels holding an item and selects it. The tree scrolls to the selected row on its own. */
export function revealItem(id: string, key = id): void {
  const isWithin = key !== id;
  const isLoose = isDraft(docOf(id));
  if (!isLoose && !nodeOf(id)) {
    void whenTree(() => Boolean(nodeOf(id))).then((found) => found && revealItem(id, key));
    return;
  }
  const parents = pathTo(id)
    .slice(0, isWithin ? undefined : -1)
    .map((node) => node.id);
  setOpen(isLoose ? [DRAFTS, ...(isWithin ? [id] : [])] : parents, true);
  if (isFiltering(useTreeView.getState().filter)) setFilter(NO_FILTER);
  select([isLoose && !isWithin ? `draft/${id}` : key]);
}

export type CollectionOrder = 'manual' | 'name' | 'recent';

export const useCollectionOrder = () => useMemory<CollectionOrder>(ORDER, 'manual');

/** Stars and view order belong to this machine, so they are not in files. */
function useStarred(): Set<string> {
  const [ids] = useMemory<string[]>(STARRED, NONE);
  return useMemo(() => new Set(ids), [ids]);
}

export const isStarred = (id: string): boolean => recall<string[]>(STARRED, NONE).includes(id);

export function setStarred(ids: string[], starred: boolean): void {
  const { nodes } = useTree.getState();
  const others = recall<string[]>(STARRED, NONE).filter((id) => nodes[id] && !ids.includes(id));
  remember(STARRED, starred ? [...others, ...ids] : others);
}

export const byName = new Intl.Collator('vi', { numeric: true, sensitivity: 'base' }).compare;

function sortRoots(
  roots: string[],
  order: CollectionOrder,
  starred: Set<string>,
  { nameOf, usedAt }: { nameOf: (id: string) => string; usedAt: (id: string) => number },
): string[] {
  const compare = {
    manual: () => 0,
    name: (a: string, b: string) => byName(nameOf(a), nameOf(b)),
    recent: (a: string, b: string) => usedAt(b) - usedAt(a),
  }[order];
  const first = (id: string) => (starred.has(id) ? 0 : 1);
  return roots.toSorted((a, b) => first(a) - first(b) || compare(a, b));
}

/** Collections in the viewed order, and what is needed to reorder them. */
export function useRoots(): { shown: string[]; order: RootOrder } {
  const roots = useTree((state) => state.collections);
  const names = useTree(({ collections, nodes }) =>
    collections.map((id) => nodes[id]?.name).join('\n'),
  );
  const [order] = useCollectionOrder();
  const starred = useStarred();
  // Last use is only read when the list changes: if clicking a request made its whole collection jump to the
  // top, the pointer would lose its place.
  // biome-ignore lint/correctness/useExhaustiveDependencies: a change in `names` means sort again
  return useMemo(() => {
    const used = recall<Record<string, number>>(RECENT, {});
    const nameOf = (id: string) => useTree.getState().nodes[id]?.name ?? '';
    const shown = sortRoots(roots, order, starred, { nameOf, usedAt: (id) => used[id] ?? 0 });
    return { shown, order: { roots, isManual: order === 'manual', starred } };
  }, [roots, names, order, starred]);
}

useTabs.subscribe(({ active }, before) => {
  if (active?.type !== 'item' || active.id === before.active?.id) return;
  const [root] = pathTo(active.id);
  if (root?.kind !== 'collection') return;
  const { nodes } = useTree.getState();
  const known = Object.entries(recall<Record<string, number>>(RECENT, {})).filter(
    ([id]) => nodes[id],
  );
  remember(RECENT, { ...Object.fromEntries(known), [root.id]: Date.now() });
});
