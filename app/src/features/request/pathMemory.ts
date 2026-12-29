import type { Field } from '@/engine/api';
import { currentWorkspace } from '@/engine/client';

/** Values of path variables just gone from the address, per request. */
const gone = new Map<string, Map<string, Field>>();

/**
 * Deleting a `:name` segment by mistake and retyping it keeps value and description. Remembered only for this
 * session: written to the file the request would carry variables no longer in the address.
 */
export function recallPaths(id: string, before: Field[], after: Field[]): Field[] {
  // Two workspaces can hold the same ID, for example two copies of one repository.
  const key = `${currentWorkspace()} ${id}`;
  const kept = gone.get(key) ?? new Map<string, Field>();
  const isIn = (rows: Field[], { name }: Field) => rows.some((row) => row.name === name);
  for (const row of before) if (row.value && !isIn(after, row)) kept.set(row.name, row);
  if (kept.size) gone.set(key, kept);
  // A segment still in the address but empty means the user cleared its value, so it must not be refilled.
  return after.map((row) => (row.value || isIn(before, row) ? row : (kept.get(row.name) ?? row)));
}
