import type { Doc } from '@/engine/api';

/**
 * Returns `false` to keep a version from being written to file, for example while it holds hardcoded keys.
 * `old` is the file's version when only a part is edited: then only what is added is checked.
 */
export type SaveGuard = (id: string, doc: Doc, old?: Doc) => Promise<boolean>;

const guards = new Set<SaveGuard>();

export function addSaveGuard(guard: SaveGuard): () => void {
  guards.add(guard);
  return () => void guards.delete(guard);
}

export async function mayWrite(id: string, doc: Doc, old?: Doc): Promise<boolean> {
  for (const guard of guards) if (!(await guard(id, doc, old))) return false;
  return true;
}
