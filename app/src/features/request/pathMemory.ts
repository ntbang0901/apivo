import type { Field } from '@/engine/api';
import { currentWorkspace } from '@/engine/client';

/** Giá trị của những biến đường dẫn vừa biến khỏi địa chỉ, theo từng request. */
const gone = new Map<string, Map<string, Field>>();

/**
 * Xóa nhầm một đoạn `:tên` rồi gõ lại đúng tên thì giá trị và mô tả còn đó. Chỉ nhớ trong phiên này:
 * ghi vào file thì request mang theo những biến không còn trong địa chỉ.
 */
export function recallPaths(id: string, before: Field[], after: Field[]): Field[] {
  // Hai workspace có thể chứa cùng một ID, ví dụ hai bản sao của một repo.
  const key = `${currentWorkspace()} ${id}`;
  const kept = gone.get(key) ?? new Map<string, Field>();
  const isIn = (rows: Field[], { name }: Field) => rows.some((row) => row.name === name);
  for (const row of before) if (row.value && !isIn(after, row)) kept.set(row.name, row);
  if (kept.size) gone.set(key, kept);
  // Đoạn vẫn nằm trong địa chỉ mà trống là do người dùng tự xóa giá trị, không được điền lại.
  return after.map((row) => (row.value || isIn(before, row) ? row : (kept.get(row.name) ?? row)));
}
