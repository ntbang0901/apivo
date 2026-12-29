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

/** JSON with the same content as the form or text body being sent. `null` when it cannot be converted. */
export function jsonBodyOf({ type, form, text }: BodyDoc): string | null {
  // Keeps the text, since reading and writing back rounds large numbers.
  if (type === 'text') return isJsonBlock(text) ? text : null;
  if (type !== 'form') return null;
  const fields = form.filter(({ enabled, name }) => enabled && name);
  const [only] = fields;
  if (!only) return null;
  // A whole JSON block pasted into a name cell.
  if (fields.length === 1 && !only.value && isJsonBlock(only.name)) return only.name;
  const values = new Map<string, string[]>();
  for (const { name, value } of fields)
    values.set(name, [...(values.get(name) ?? []), value ?? '']);
  const entries = [...values].map(([name, all]) => [name, all.length > 1 ? all : all[0]]);
  return JSON.stringify(Object.fromEntries(entries), null, 2);
}
