/** Một lần đổi cài đặt tính tới từng ô. Ô mang `null` là bỏ đi để lấy lại mặc định. */
import { equal } from './equal';

export type Patch = Record<string, unknown>;

/** Danh sách theo tên, thay cả danh sách chứ không ghép từng mục. */
const WHOLE = new Set(['shortcuts']);

function isGroup(key: string, value: unknown): value is Patch {
  return !WHOLE.has(key) && !!value && typeof value === 'object' && !Array.isArray(value);
}

/** Những ô của `change` khác với `before`, và những ô của nhóm mà `change` đã bỏ. */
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

/** Gộp `patch` vào `into`, ô sau thắng. Vẫn giữ `null` để còn gửi đi. */
export function gather(into: Patch, patch: Patch): void {
  for (const [key, value] of Object.entries(patch)) {
    const old = into[key];
    into[key] = isGroup(key, value) && isGroup(key, old) ? { ...old, ...value } : value;
  }
}

/** Bộ cài đặt sau khi áp `patch`. */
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

/** Bỏ khỏi `waiting` những ô đã gửi đi mà chưa bị đổi tiếp. */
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
