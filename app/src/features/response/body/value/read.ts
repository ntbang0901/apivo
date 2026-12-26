import type { ViewOf } from '@/engine/api';
import { call } from '@/engine/client';
import type { Path } from '@/features/parts/jsonPath';
import type { Place } from '../text/TextPane';

export interface Value {
  /** `null` khi giá trị do bộ lọc tính ra chứ không có sẵn trong response. */
  path: Path | null;
  /** Chữ JSON. */
  raw: string;
  /** Như `raw`, nhưng chuỗi thì bỏ dấu nháy và dấu thoát. */
  text: string;
}

export async function readValue(view: ViewOf, place: Place): Promise<Value | null> {
  const params = { view, ...place };
  const [found, raw] = await Promise.all([
    call('response.at', params),
    call('response.value', params),
  ]);
  if (!found || raw === null) return null;
  return { path: found.path, raw, text: plainText(raw) };
}

export function plainText(raw: string): string {
  if (!raw.startsWith('"')) return raw;
  try {
    return JSON.parse(raw) as string;
  } catch {
    return raw;
  }
}
