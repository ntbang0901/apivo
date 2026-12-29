import type { ConsoleBody, ConsoleEntry, JsonValue } from '@/engine/api';
import { readable } from '@/features/parts/readable';
import { fold } from '@/search/match';
import { equal } from '@/state/equal';

export type Filter = 'all' | 'error' | 'warn' | 'log' | 'network';

/** The types a line belongs to. A failed send is both network and error. */
function kindsOf(body: ConsoleBody): Filter[] {
  switch (body.type) {
    case 'log':
      return [body.level === 'error' || body.level === 'warn' ? body.level : 'log'];
    case 'warning':
      return ['warn'];
    case 'query':
      return [body.error ? 'error' : 'log'];
    case 'keystore':
      return body.error ? ['network', 'error'] : ['network'];
    case 'traffic':
      return body.error ? ['network', 'error'] : ['network'];
    default:
      return ['error'];
  }
}

export const isError = ({ body }: ConsoleEntry) => kindsOf(body).includes('error');

const valueText = (value: JsonValue) => (typeof value === 'string' ? value : JSON.stringify(value));

/** The line's content as text, for searching, copying and saving. Secrets are always masked. */
export function textOf({ body }: ConsoleEntry): string {
  switch (body.type) {
    case 'log':
      return (body.masked ?? body.values).flatMap(readable).map(valueText).join(' ');
    case 'warning':
      return body.text;
    case 'scriptError':
      return `${body.problem.name}: ${body.problem.message}`;
    case 'testFailed':
      return [body.test.name, body.test.message].filter(Boolean).join(': ');
    case 'query':
      return [body.dataset, body.sql, body.error ?? body.rows].join(' ');
    case 'keystore':
      return [body.store, body.item, body.what, body.error ?? body.status]
        .filter((part) => part !== null)
        .join(' ');
    case 'traffic': {
      const last = body.hops.at(-1);
      return [
        last?.method,
        last?.maskedUrl ?? last?.url,
        body.error?.message ?? last?.response?.status,
      ]
        .filter((part) => part !== undefined)
        .join(' ');
    }
  }
}

/** Searching thousands of lines after every keystroke cannot strip accents from scratch each time. */
const folded = new WeakMap<ConsoleEntry, string>();

function searchable(entry: ConsoleEntry): string {
  const known = folded.get(entry);
  if (known !== undefined) return known;
  const text = fold(`${textOf(entry)} ${entry.name ?? ''}`);
  folded.set(entry, text);
  return text;
}

export function isShown(entry: ConsoleEntry, filter: Filter, query: string): boolean {
  if (filter !== 'all' && !kindsOf(entry.body).includes(filter)) return false;
  return !query || searchable(entry).includes(fold(query));
}

export interface Line {
  entry: ConsoleEntry;
  /** How many times this line repeats in a row. */
  count: number;
  lastAt: number;
}

/** Groups identical adjacent lines. Each network round trip stays its own line. */
export function linesOf(entries: ConsoleEntry[]): Line[] {
  const lines: Line[] = [];
  for (const entry of entries) {
    const before = lines.at(-1);
    if (before && isSame(before.entry, entry)) {
      before.count += 1;
      before.lastAt = entry.at;
    } else {
      lines.push({ entry, count: 1, lastAt: entry.at });
    }
  }
  return lines;
}

const isSame = (one: ConsoleEntry, other: ConsoleEntry) =>
  one.body.type !== 'traffic' &&
  one.body.type !== 'keystore' &&
  one.name === other.name &&
  one.item === other.item &&
  equal(one.body, other.body);
