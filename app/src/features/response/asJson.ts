import type { BodyDoc } from '@/engine/api';

function isJsonBlock(text: string): boolean {
  if (!/^\s*[[{]/.test(text)) return false;
  try {
    JSON.parse(text);
    return true;
  } catch {
    return false;
  }
}

/** JSON cùng nội dung với body đang gửi dạng form hay chữ. `null` khi không đổi được. */
export function jsonBodyOf({ type, form, text }: BodyDoc): string | null {
  // Giữ nguyên chữ, vì đọc rồi viết lại làm tròn số lớn.
  if (type === 'text') return isJsonBlock(text) ? text : null;
  if (type !== 'form') return null;
  const fields = form.filter(({ enabled, name }) => enabled && name);
  const [only] = fields;
  if (!only) return null;
  // Cả khối JSON bị dán vào ô tên.
  if (fields.length === 1 && !only.value && isJsonBlock(only.name)) return only.name;
  const values = new Map<string, string[]>();
  for (const { name, value } of fields)
    values.set(name, [...(values.get(name) ?? []), value ?? '']);
  const entries = [...values].map(([name, all]) => [name, all.length > 1 ? all : all[0]]);
  return JSON.stringify(Object.fromEntries(entries), null, 2);
}
