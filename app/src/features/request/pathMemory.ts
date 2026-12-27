import type { Field } from '@/engine/api';

/** Giá trị của những biến đường dẫn vừa biến khỏi địa chỉ, theo từng request. */
const gone = new Map<string, Map<string, Field>>();

/**
 * Xóa nhầm một đoạn `:tên` rồi gõ lại đúng tên thì giá trị và mô tả còn đó. Chỉ nhớ trong phiên này:
 * ghi vào file thì request mang theo những biến không còn trong địa chỉ.
 */
export function recallPaths(id: string, before: Field[], after: Field[]): Field[] {
  const kept = gone.get(id) ?? new Map<string, Field>();
  for (const row of before) {
    if (row.value && !after.some(({ name }) => name === row.name)) kept.set(row.name, row);
  }
  if (kept.size) gone.set(id, kept);
  return after.map((row) => {
    const old = kept.get(row.name);
    const isNew = !before.some(({ name }) => name === row.name);
    return old && (isNew || !row.value) && !row.value ? { ...old, name: row.name } : row;
  });
}
