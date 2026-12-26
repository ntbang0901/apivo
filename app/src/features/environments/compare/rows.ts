import { likeBefore } from '@/editor/ValueForm';
import type { EnvironmentDoc, VariableDoc } from '@/engine/api';

export type Docs = Record<string, EnvironmentDoc | undefined>;

export type Cell =
  | { state: 'own'; row: VariableDoc }
  /** Lấy từ môi trường khác. */
  | { state: 'inherited'; row: VariableDoc; from: string }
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

function cellOf(id: string, name: string, docs: Docs): Cell {
  const own = rowIn(docs[id], name);
  if (own) return { state: 'own', row: own };
  const seen = new Set([id]);
  for (let at = docs[id]?.extends; at && !seen.has(at); at = docs[at]?.extends) {
    seen.add(at);
    const row = rowIn(docs[at], name);
    if (row) return { state: 'inherited', row, from: at };
  }
  const off = rowIn(docs[id], name, false);
  return off ? { state: 'off', row: off } : { state: 'missing' };
}

/** `more` là những tên vừa thêm mà chưa môi trường nào có giá trị. */
export function compareRows(ids: string[], docs: Docs, more: string[] = []): CompareRow[] {
  const names = new Set([
    ...ids.flatMap((id) => docs[id]?.variables.map(({ name }) => name) ?? []),
    ...more,
  ]);
  names.delete('');
  return [...names].map((name) => {
    const cells = ids.map((id) => cellOf(id, name, docs));
    return {
      name,
      secret: cells.some((cell) => cell.state !== 'missing' && cell.row.secret),
      cells,
      isMissing: cells.some(({ state }) => state === 'missing' || state === 'off'),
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
