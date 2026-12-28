/** A settings change down to single fields. A `null` field is removed to get the default back. */
import { equal } from './equal';

export type Patch = Record<string, unknown>;

/** Lists keyed by name, replaced as a whole rather than merged entry by entry. */
const WHOLE = new Set(['shortcuts']);

function isGroup(key: string, value: unknown): value is Patch {
  return !WHOLE.has(key) && !!value && typeof value === 'object' && !Array.isArray(value);
}

/** The fields of `change` that differ from `before`, and the group fields that `change` dropped. */
export function changedFields(before: Patch, change: Patch): Patch {
  const result: Patch = {};
  for (const [key, value] of Object.entries(change)) {
    const old = before[key];
    if (!isGroup(key, value) || !isGroup(key, old)) {
      result[key] = value ?? null;
      continue;
    }
    const inner: Patch = {};
    for (const name of new Set([...Object.keys(old), ...Object.keys(value)])) {
      if (!equal(old[name], value[name])) inner[name] = value[name] ?? null;
    }
    if (Object.keys(inner).length) result[key] = inner;
  }
  return result;
}

/** Merges `patch` into `into`, the later field winning. `null` is kept so that it is still sent. */
export function gather(into: Patch, patch: Patch): void {
  for (const [key, value] of Object.entries(patch)) {
    const old = into[key];
    into[key] = isGroup(key, value) && isGroup(key, old) ? { ...old, ...value } : value;
  }
}

/** The settings after `patch` is applied. */
export function patched<T extends object>(settings: T, patch: Patch): T {
  const result = { ...settings } as Patch;
  for (const [key, value] of Object.entries(patch)) {
    const old = result[key];
    if (!isGroup(key, value) || !isGroup(key, old)) {
      result[key] = value;
      continue;
    }
    const group = { ...old, ...value };
    for (const [name, one] of Object.entries(group)) if (one === null) delete group[name];
    result[key] = group;
  }
  return result as T;
}

/** Removes from `waiting` the fields that were sent and not changed since. */
export function settle(waiting: Patch, sent: Patch): void {
  for (const [key, value] of Object.entries(sent)) {
    const now = waiting[key];
    if (isGroup(key, value) && isGroup(key, now)) {
      const left = { ...now };
      for (const [name, one] of Object.entries(value)) {
        if (equal(left[name], one)) delete left[name];
      }
      waiting[key] = left;
      if (!Object.keys(left).length) delete waiting[key];
    } else if (equal(now, value)) {
      delete waiting[key];
    }
  }
}
