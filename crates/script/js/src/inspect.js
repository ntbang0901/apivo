// Turns any value into JSON for printing to the console. This file also runs in Node when generating fixtures, so types
// are recognised by the [[Class]] tag rather than instanceof: values there come from another context.
const MAX_DEPTH = 60;
const MAX_BYTES = 10_000;
// A print longer than this is unreadable, while walking all of a large object uses up the script's memory.
const MAX_VALUES = 50_000;
const MAX_TEXT = 5_000_000;
const CUT = '… (not printed in full)';

// What may still be printed in the current `encode` call.
let left = { values: 0, text: 0 };

const tagOf = (value) => Object.prototype.toString.call(value).slice(8, -1);

// `limits` is for calls that need all the data, not just a view of it.
function encode(value, limits = { values: MAX_VALUES, text: MAX_TEXT }) {
  const outer = left;
  left = { ...limits };
  try {
    return walk(value, []);
  } finally {
    // A user's getter may call `console.log` while printing.
    left = outer;
  }
}

function text(value) {
  const shown = value.length > left.text ? value.slice(0, left.text) + CUT : value;
  left.text = Math.max(0, left.text - value.length);
  return shown;
}

// Like `Array.from(items, change)`, but stops once enough has been printed.
function take(items, change) {
  const out = [];
  for (const item of items) {
    if (left.values <= 0) {
      out.push(CUT);
      break;
    }
    out.push(change(item));
  }
  return out;
}

function walk(value, path) {
  left.values -= 1;
  switch (typeof value) {
    case 'string':
      return text(value);
    case 'boolean':
      return value;
    case 'undefined':
      return 'undefined';
    case 'number':
      return Number.isFinite(value) ? value : String(value);
    case 'bigint':
      return `${value}n`;
    case 'symbol':
      return value.toString();
    case 'function':
      return value.name ? `[Function: ${value.name}]` : '[Function]';
    default:
  }
  if (value === null) return null;
  if (path.includes(value)) return '[Circular]';
  if (path.length >= MAX_DEPTH) return Array.isArray(value) ? '[Array]' : '[Object]';
  const inner = [...path, value];
  try {
    return object(value, inner);
  } catch (error) {
    // A user's getter or Proxy may throw; printing must not break the script.
    return `[could not read: ${reason(error)}]`;
  }
}

function reason(error) {
  try {
    return String(error?.message ?? error);
  } catch {
    return 'unknown error';
  }
}

function object(value, path) {
  const tag = tagOf(value);
  if (tag === 'Error' || value instanceof Error) return failure(value, path);
  if (typeof value.toJSON === 'function' && tag !== 'Date') return walk(value.toJSON(), path);
  if (Array.isArray(value)) return take(value, (item) => walk(item, path));
  if (ArrayBuffer.isView(value) && tag !== 'DataView') {
    const data = Array.from(value.subarray(0, MAX_BYTES), (item) => walk(item, path));
    return value.length > MAX_BYTES ? { type: tag, length: value.length, data } : { type: tag, data };
  }
  switch (tag) {
    case 'Date':
      return Number.isNaN(value.getTime()) ? 'Invalid Date' : value.toISOString();
    case 'RegExp':
      return String(value);
    case 'Boolean':
    case 'Number':
    case 'String':
      return walk(value.valueOf(), path);
    case 'Map':
      return { type: 'Map', entries: take(value, ([key, item]) => [walk(key, path), walk(item, path)]) };
    case 'Set':
      return { type: 'Set', values: take(value, (item) => walk(item, path)) };
    case 'ArrayBuffer':
      return `[ArrayBuffer { byteLength: ${value.byteLength} }]`;
    case 'Promise':
    case 'WeakMap':
    case 'WeakSet':
    case 'WeakRef':
      return `[${tag}]`;
    default:
      return fields(value, path);
  }
}

function fields(value, path) {
  const out = {};
  for (const key of Object.keys(value)) {
    if (left.values <= 0) {
      out['…'] = CUT;
      break;
    }
    const shown = walk(value[key], path);
    // Assigning `out.__proto__` directly would change the prototype instead of creating a key.
    if (key === '__proto__') Object.defineProperty(out, key, { value: shown, enumerable: true, configurable: true, writable: true });
    else out[key] = shown;
  }
  return out;
}

function failure(error, path) {
  const { stack, ...own } = fields(error, path);
  return { type: 'Error', name: String(error.name), message: String(error.message), ...own };
}

module.exports = { encode };
