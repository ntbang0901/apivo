import { likeBefore } from '@/editor/ValueForm';
import type { EnvironmentDoc, LocalValue, VariableDoc } from '@/engine/api';

export type Docs = Record<string, EnvironmentDoc | undefined>;
export type LocalOf = (id: string) => LocalValue[];

export type Cell =
  | { state: 'own'; row: VariableDoc }
  /** Taken from another environment. */
  | { state: 'inherited'; row: VariableDoc; from: string }
  /** This machine has a value but the file does not declare it, so other machines lack it. */
  | { state: 'local'; row: VariableDoc }
  /** There is a row but it is off, so it counts as absent. */
  | { state: 'off'; row: VariableDoc }
  | { state: 'missing' };

export interface CompareRow {
  name: string;
  /** Some environment keeps it secret, so the value in every environment has to go to encrypted storage. */
  secret: boolean;
  /** In the same order as the columns. */
  cells: Cell[];
  isMissing: boolean;
}

/** Within one environment the later row of the same name wins. */
const rowIn = (doc: EnvironmentDoc | undefined, name: string, enabled = true) =>
  doc?.variables.findLast((one) => one.name === name && one.enabled === enabled);

/** No usable value yet. */
export const lacks = (state: Cell['state']) => state === 'missing' || state === 'off';

const isKept = (one: LocalValue) => !one.removed;

/** A variable not in the file for which this machine already has a value. */
function localRow(name: string, locals: LocalValue[]): VariableDoc | undefined {
  const { value, secret } = locals.find((one) => one.name === name && isKept(one)) ?? {};
  if (value === undefined || secret === undefined) return;
  return { name, value, secret, description: '', enabled: true };
}

function cellOf(id: string, name: string, docs: Docs, localOf: LocalOf): Cell {
  const own = rowIn(docs[id], name);
  if (own) return { state: 'own', row: own };
  const off = rowIn(docs[id], name, false);
  const local = off ? undefined : localRow(name, localOf(id));
  if (local) return { state: 'local', row: local };
  const seen = new Set([id]);
  for (let at = docs[id]?.extends; at && !seen.has(at); at = docs[at]?.extends) {
    seen.add(at);
    const row = rowIn(docs[at], name) ?? localRow(name, localOf(at));
    if (row) return { state: 'inherited', row, from: at };
  }
  return off ? { state: 'off', row: off } : { state: 'missing' };
}

/** `more` are newly added names no environment has a value for yet. */
export function compareRows(
  ids: string[],
  docs: Docs,
  localOf: LocalOf,
  more: string[] = [],
): CompareRow[] {
  const names = new Set([
    ...ids.flatMap((id) => docs[id]?.variables.map(({ name }) => name) ?? []),
    ...ids.flatMap((id) =>
      localOf(id)
        .filter(isKept)
        .map(({ name }) => name),
    ),
    ...more,
  ]);
  names.delete('');
  return [...names].map((name) => {
    const cells = ids.map((id) => cellOf(id, name, docs, localOf));
    return {
      name,
      secret: cells.some((cell) => cell.state !== 'missing' && cell.row.secret),
      cells,
      isMissing: cells.some(({ state }) => lacks(state)),
    };
  });
}

/** Sets a variable's value, adding a row if needed. An off row is turned on. */
export function withValue(doc: EnvironmentDoc, name: string, text: string): EnvironmentDoc {
  const { variables } = doc;
  const on = variables.findLastIndex((one) => one.name === name && one.enabled);
  const at = on < 0 ? variables.findLastIndex((one) => one.name === name) : on;
  const old = variables[at];
  const added = { name, value: text, description: '', secret: false, enabled: true };
  return {
    ...doc,
    variables: old
      ? variables.with(at, { ...old, value: likeBefore(text, old.value), enabled: true })
      : [...variables, added],
  };
}
