import type { Field, RequestDoc } from '@/engine/api';
import { blankField } from '@/state/blank';

type UrlParts = Pick<RequestDoc, 'url' | 'params' | 'pathParams'>;

/** The URL as the user sees it: the address, then enabled params, then what follows `#`. */
export function showUrl({ url, params }: Pick<RequestDoc, 'url' | 'params'>): string {
  const shown = params.filter(({ enabled }) => enabled);
  if (!shown.length) return url;
  const [address, hash] = cut(url, '#');
  const query = shown.map(({ name, value }) =>
    value === null
      ? escapeOnly(name, '&#=')
      : `${escapeOnly(name, '&#=')}=${escapeOnly(value, '&#')}`,
  );
  return `${address}?${query.join('&')}${hash === null ? '' : `#${hash}`}`;
}

/** Splits a URL the user just typed, keeping descriptions and disabled rows of the old table. */
export function readUrl(text: string, old: UrlParts): UrlParts {
  const [front, hash] = cut(text.replace(/^\s+/, ''), '#');
  const [address, query] = cut(front, '?');
  const url = hash === null ? address : `${address}#${hash}`;
  return {
    url,
    params: mergeParams(query === null ? [] : parseQuery(query), old.params),
    pathParams: readPathParams(url, old.pathParams),
  };
}

/**
 * Hand-written or externally edited files may put the whole query in `url`. The table has to show the params
 * the address bar shows.
 */
export function splitQuery({ url, params }: Pick<RequestDoc, 'url' | 'params'>) {
  const [front, hash] = cut(url, '#');
  const [address, query] = cut(front, '?');
  if (query === null) return { url, params };
  return {
    url: hash === null ? address : `${address}#${hash}`,
    params: [...parseQuery(query), ...params],
  };
}

/** The `:name` segments of the path, with values filled in before. */
export function readPathParams(url: string, old: Field[]): Field[] {
  const names = [...new Set(pathOf(url).flatMap((part) => /^:([^.]+)/.exec(part)?.[1] ?? []))];
  const known = new Map(old.map((row) => [row.name, row]));
  // While a segment's name is being edited the value follows its position.
  const renamed = names.length === old.length;
  return names.map((name, index) => {
    const place = old[index];
    const moved = renamed && place && !names.includes(place.name) ? place : undefined;
    return { ...(known.get(name) ?? moved ?? blankField()), name };
  });
}

/** Where each `:name` segment is in the address, to color and click. */
export function pathSpots(url: string): { name: string; from: number; to: number }[] {
  const [address] = cut(cut(url, '#')[0], '?');
  const scheme = /^[^{}/:?#]*:\/\/\/*/.exec(address)?.[0].length ?? 0;
  const first = indexOutside(address, '/', scheme);
  if (first < 0) return [];
  return [...address.slice(first).matchAll(/(?<=\/):([^/.{}]+)/g)].map((found) => {
    const from = first + found.index;
    return { name: found[1] ?? '', from, to: from + found[0].length };
  });
}

function pathOf(url: string): string[] {
  const [address] = cut(cut(url, '#')[0], '?');
  const scheme = /^[^{}/:?#]*:\/\/\/*/.exec(address)?.[0] ?? '';
  const [, path] = cut(address.slice(scheme.length), '/');
  return path?.split('/') ?? [];
}

function parseQuery(query: string): Field[] {
  return splitOutside(query, '&').map((pair) => {
    const at = pair.indexOf('=');
    if (at < 0) return blankField({ name: pair, value: null });
    return blankField({ name: pair.slice(0, at), value: pair.slice(at + 1) });
  });
}

function mergeParams(typed: Field[], old: Field[]): Field[] {
  const before = old.filter(({ enabled }) => enabled);
  const left = [...before];
  const merged = typed.map((row, index) => {
    const same = left.findIndex(({ name }) => name === row.name);
    if (same >= 0) return { ...row, description: left.splice(same, 1)[0]?.description ?? '' };
    const renamed = typed.length === before.length ? before[index] : undefined;
    return { ...row, description: renamed?.description ?? '' };
  });
  // Disabled rows are not in the URL, so they keep their place among enabled ones.
  let on = 0;
  let added = 0;
  for (const row of old) {
    if (row.enabled) on++;
    else merged.splice(Math.min(on, typed.length) + added++, 0, row);
  }
  return merged;
}

/** Positions of `{{variables}}`, where separators mean nothing. */
const TOKEN = /\{\{[^{}]*\}\}/g;

function cut(text: string, separator: string): [string, string | null] {
  const at = indexOutside(text, separator, 0);
  return at < 0 ? [text, null] : [text.slice(0, at), text.slice(at + separator.length)];
}

function splitOutside(text: string, separator: string): string[] {
  const [first, rest] = cut(text, separator);
  return rest === null ? [first] : [first, ...splitOutside(rest, separator)];
}

function indexOutside(text: string, wanted: string, from: number): number {
  const at = text.indexOf(wanted, from);
  if (at < 0) return -1;
  for (const token of text.matchAll(TOKEN)) {
    const end = token.index + token[0].length;
    if (token.index < at && at < end) return indexOutside(text, wanted, end);
  }
  return at;
}

/** Only encodes characters that would change how the URL is read. */
function escapeOnly(text: string, special: string): string {
  let shown = '';
  let from = 0;
  const plain = (part: string) =>
    [...part].map((c) => (special.includes(c) ? encodeURIComponent(c) : c)).join('');
  for (const token of text.matchAll(TOKEN)) {
    shown += plain(text.slice(from, token.index)) + token[0];
    from = token.index + token[0].length;
  }
  return (shown + plain(text.slice(from))).replace(/\n/g, '%0A');
}
