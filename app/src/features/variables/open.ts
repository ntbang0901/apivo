import type { Doc } from '@/engine/api';
import { openPlace } from '@/shell/openPlace';

/**
 * Opens the declaration and selects the variable name. A script-created variable with no row goes to the top
 * of the table.
 */
export function openVariable(scope: string, name: string): Promise<void> {
  return openPlace(scope, (doc) => {
    const row = rowOf(doc, name);
    return { pointer: `/variables/${row ?? 0}/name`, from: 0, to: row === null ? 0 : name.length };
  });
}

/** In one place the later variable of the same name wins. */
function rowOf(doc: Doc, name: string): number | null {
  if (!('variables' in doc)) return null;
  const row = doc.variables.findLastIndex((one) => one.name === name);
  return row < 0 ? null : row;
}
