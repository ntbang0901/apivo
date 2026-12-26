import { likeBefore } from '@/editor/ValueForm';
import type { EnvironmentDoc, LocalValue, VariableDoc } from '@/engine/api';

export type Docs = Record<string, EnvironmentDoc | undefined>;
export type LocalOf = (id: string) => LocalValue[];

export type Cell =
  | { state: 'own'; row: VariableDoc }
  /** Lấy từ môi trường khác. */
  | { state: 'inherited'; row: VariableDoc; from: string }
  /** Máy này có giá trị nhưng file chưa khai báo, nên máy khác thì thiếu. */
  | { state: 'local'; row: VariableDoc }
  /** Có dòng nhưng đang tắt, nên coi như chưa có. */
  | { state: 'off'; row: VariableDoc }
  | { state: 'missing' };

export interface CompareRow {
  name: string;
  /** Có môi trường giữ nó bí mật, nên giá trị ở mọi môi trường đều phải vào kho mã hóa. */
  secret: boolean;
  /** Theo đúng thứ tự các cột. */
  cells: Cell[];
  isMissing: boolean;
}

/** Trong một môi trường, dòng cùng tên đứng sau thắng. */
const rowIn = (doc: EnvironmentDoc | undefined, name: string, enabled = true) =>
  doc?.variables.findLast((one) => one.name === name && one.enabled === enabled);

/** Chưa có giá trị nào dùng được. */
export const lacks = (state: Cell['state']) => state === 'missing' || state === 'off';

const isKept = (one: LocalValue) => !one.removed;

/** Biến chưa có trong file mà máy này đã có giá trị. */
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

/** `more` là những tên vừa thêm mà chưa môi trường nào có giá trị. */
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

/** Đặt giá trị cho một biến, thêm dòng nếu chưa có. Dòng đang tắt thì được bật lên. */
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
