import type { JsonValue } from '@/engine/api';

/**
 * When a script prints an error, `Map` or `Set` the engine sends an object describing it. Returns the parts
 * to show, the way script writers are used to reading them.
 */
export function readable(value: JsonValue): JsonValue[] {
  if (value === null || typeof value !== 'object' || Array.isArray(value)) return [value];
  const { type, ...rest } = value;
  if (type === 'Error' && typeof rest.name === 'string' && typeof rest.message === 'string') {
    const { name, message, ...extra } = rest;
    const text = message ? `${name}: ${message}` : name;
    return Object.keys(extra).length ? [text, extra] : [text];
  }
  const isOnly = (key: string) => Object.keys(rest).length === 1 && Array.isArray(rest[key]);
  if (type === 'Map' && isOnly('entries')) return collection('Map', rest.entries);
  if (type === 'Set' && isOnly('values')) return collection('Set', rest.values);
  return [value];
}

function collection(name: string, items: JsonValue | undefined): JsonValue[] {
  const list = Array.isArray(items) ? items : [];
  return [`${name}(${list.length})`, list];
}
