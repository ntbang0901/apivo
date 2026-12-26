import type { Doc } from '@/engine/api';

/** Trả về `false` để một bản chưa được ghi vào file, ví dụ vì nó còn khóa viết thẳng. */
export type SaveGuard = (id: string, doc: Doc) => Promise<boolean>;

const guards = new Set<SaveGuard>();

export function addSaveGuard(guard: SaveGuard): () => void {
  guards.add(guard);
  return () => void guards.delete(guard);
}

export async function mayWrite(id: string, doc: Doc): Promise<boolean> {
  for (const guard of guards) if (!(await guard(id, doc))) return false;
  return true;
}
