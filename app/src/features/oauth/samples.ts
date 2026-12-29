import type { JsonValue, SampleView } from '@/engine/api';

/** A place in a response that may hold a token. */
export interface Spot {
  source: 'body' | 'header' | 'cookie';
  /** A JSONPath, header name or cookie name. */
  path: string;
  /** A sample value, secrets masked. */
  value: string;
}

const MOST_SPOTS = 2_000;

/** Every scalar in the sample response, in order of appearance. */
export function spotsOf({ body, headers, cookies }: SampleView): Spot[] {
  const spots: Spot[] = [];
  const walk = (value: JsonValue, path: string) => {
    if (spots.length >= MOST_SPOTS) return;
    if (Array.isArray(value)) {
      for (const [index, child] of value.entries()) walk(child, `${path}[${index}]`);
    } else if (value !== null && typeof value === 'object') {
      for (const [key, child] of Object.entries(value)) walk(child, path + step(key));
    } else if (value !== null) {
      spots.push({ source: 'body', path, value: String(value) });
    }
  };
  if (body !== null) walk(body, '$');
  return [
    ...spots,
    ...cookies.map(({ name, value }): Spot => ({ source: 'cookie', path: name, value })),
    ...headers.map(({ name, value }): Spot => ({ source: 'header', path: name, value })),
  ];
}

/** Names with spaces, dots or accented letters must be in brackets. */
function step(key: string): string {
  if (/^[A-Za-z_][A-Za-z0-9_]*$/.test(key)) return `.${key}`;
  return `['${key.replace(/[\\']/g, '\\$&')}']`;
}

const TOKEN = /token|jwt|bearer|session|sid$/i;

/** The likeliest token, preselected for the user. */
export const likeliest = (spots: Spot[]): Spot | undefined =>
  spots.find(({ path }) => /access_?token/i.test(path)) ??
  spots.find(({ path }) => TOKEN.test(path) && !/refresh|type|expires/i.test(path));
