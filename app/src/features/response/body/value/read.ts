import type { ViewOf } from '@/engine/api';
import { call } from '@/engine/client';
import type { Path } from '@/features/parts/jsonPath';
import type { Place } from '../text/TextPane';

export interface Value {
  /** `null` when the value was computed by the filter and does not exist in the response. */
  path: Path | null;
  /** JSON text. */
  raw: string;
  /** Like `raw`, but strings lose their quotes and escapes. */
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
