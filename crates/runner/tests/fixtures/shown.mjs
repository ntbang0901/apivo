// Converts what the reference reports into the shape of tests/postman/shown.rs.
import { types } from 'node:util';

/** The OS assigns a different port each time; written to file it becomes a fixed number. */
const PORT = '4242';

/** Only replaces a port standing alone, not one inside a longer number. Extra leading zeros of the port stay. */
export function withoutPort(value, port) {
  const text = JSON.stringify(value, (_key, item) => (typeof item === 'string' ? item.toWellFormed() : item));
  return JSON.parse(text.replaceAll(new RegExp(`(?<!\\d)(0*)${port}(?!\\d)`, 'g'), (_all, zeros) => zeros + PORT));
}

// Headers each program adds, with values carrying its name or random. Those a case writer types are still compared.
const OWN = { 'user-agent': /^PostmanRuntime\//, 'postman-token': /^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$/ };

export function request({ line, headers, body }) {
  const type = headers.find(([name]) => name.toLowerCase() === 'content-type')?.[1] ?? '';
  const boundary = /boundary="?([^";]+)/.exec(type)?.[1];
  const hide = (text) => (boundary ? text.replaceAll(boundary, '__BOUNDARY__') : text);
  const isShown = ([name, value]) => {
    const key = name.toLowerCase();
    return key !== 'x-random' && !(boundary && key === 'content-length') && !OWN[key]?.test(value);
  };
  const bytes = Buffer.from(hide(body.toString('latin1')), 'latin1');
  const text = bytes.toString();
  return {
    line,
    headers: headers.filter(isShown).map(([name, value]) => [name, hide(value)]),
    body: Buffer.from(text).equals(bytes) ? text : { base64: bytes.toString('base64') },
  };
}

/** Scripts can throw values that are not Errors, such as a string. */
export function failure(error) {
  if (typeof error !== 'object' || error === null) return { name: 'Error', message: String(error) };
  return { name: error.name ?? 'Error', message: error.message ?? JSON.stringify(error) };
}

export function test(item, { name, status, error }) {
  return { item, name, status, error: error ? failure(error) : null };
}

/**
 * A console value in the JSON form s1post emits. Deliberately not reusing s1post's inspect.js: sharing it
 * would hide any bug in that file from the comparison.
 */
export function printed(value, above = []) {
  switch (typeof value) {
    case 'undefined':
    case 'symbol':
      return String(value);
    case 'bigint':
      return `${value}n`;
    case 'number':
      return Number.isFinite(value) ? value : String(value);
    case 'object':
      break;
    default:
      return value;
  }
  if (value === null) return null;
  if (above.includes(value)) return '[Circular]';
  const inner = (item) => printed(item, [...above, value]);
  if (Array.isArray(value)) return Array.from(value, inner);
  if (types.isDate(value)) return Number.isNaN(value.getTime()) ? 'Invalid Date' : value.toISOString();
  if (types.isRegExp(value)) return String(value);
  if (types.isMap(value)) return { type: 'Map', entries: Array.from(value, ([key, item]) => [inner(key), inner(item)]) };
  if (types.isSet(value)) return { type: 'Set', values: Array.from(value, inner) };
  if (types.isTypedArray(value)) return { type: value[Symbol.toStringTag], data: Array.from(value, inner) };
  return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, inner(item)]));
}

/** The reference's deprecation warnings mean nothing to s1post. */
export const isOwnAdvice = (level, values) => level === 'warn' && String(values[0]).startsWith('Using "');

export function variables(list) {
  const all = Array.isArray(list) ? list : ((list?.values ?? list)?.all?.() ?? []);
  return all.map(({ key, value, disabled }) => ({ key, value: value === undefined ? null : asJson(value), ...(disabled && { disabled }) }));
}

/** As when written to file, except cyclic objects: JSON cannot write them but the reference keeps them in variables. */
function asJson(value) {
  try {
    return JSON.parse(JSON.stringify(value) ?? 'null');
  } catch {
    return printed(value);
  }
}

/** Object-shaped variables become arrays. Type and value stay, since reading the type is the compared side's job. */
export const listed = (from) => (Array.isArray(from) ? from : Object.entries(from ?? {}).map(([key, value]) => ({ key, value })));
