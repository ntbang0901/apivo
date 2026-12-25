import { create } from 'zustand';
import { recall, remember, useMemory } from '@/state/memory';
import { everythingIn, pathTo, useTree } from '@/state/tree';

const OPEN = 'open items';
const NONE: string[] = [];

/** Dòng đang chọn, đang đổi tên và chữ đang lọc trong cây. */
export const useTreeView = create<{
  selected: string[];
  /** Dòng mà phím mũi tên đi từ đó. */
  cursor: string | null;
  renaming: string | null;
  query: string;
}>(() => ({ selected: [], cursor: null, renaming: null, query: '' }));

export function useOpenItems(): Set<string> {
  const [ids] = useMemory<string[]>(OPEN, NONE);
  return new Set(ids);
}

export function setOpen(ids: string[], open: boolean): void {
  const now = new Set(recall<string[]>(OPEN, NONE));
  for (const id of ids) {
    if (open) now.add(id);
    else now.delete(id);
  }
  const { nodes } = useTree.getState();
  remember(
    OPEN,
    [...now].filter((id) => nodes[id]),
  );
}

export const isOpenItem = (id: string) => recall<string[]>(OPEN, NONE).includes(id);

export function openEverything(roots: string[]): void {
  setOpen(
    roots.flatMap((id) => everythingIn(id).map((node) => node.id)),
    true,
  );
}

export function select(keys: string[], cursor = keys.at(-1) ?? null): void {
  useTreeView.setState({ selected: keys, cursor });
}

/** Mở các cấp chứa phần tử rồi chọn nó. Cây tự cuộn tới dòng đang chọn. */
export function revealItem(id: string): void {
  const parents = pathTo(id).slice(0, -1);
  setOpen(
    parents.map((node) => node.id),
    true,
  );
  useTreeView.setState({ query: '' });
  select([id]);
}
