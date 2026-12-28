// Replaces {{variables}} in strings, objects and arrays.
const PATTERN = /\{\{([^{}]*?)\}\}/g;
// Variables referring to each other in a circle stop here instead of running forever. Must equal the number of passes Rust uses for requests.
const MAX_PASSES = 19;

let dynamic = () => undefined;
// Reading and computing expressions is shared with sending requests, on the Rust side.
let expressions = { names: () => undefined, value: () => undefined };

// Objects become JSON, because "[object Object]" is of no use.
function text(value) {
  if (typeof value === 'function') return text(value());
  const shown = String(value);
  return typeof value === 'object' && shown.includes('[object Object]') ? JSON.stringify(value) : shown;
}

function look(name, find) {
  const own = find(name);
  return own === undefined && name[0] === '$' ? dynamic(name) : own;
}

// `{{name | function}}`. `undefined` when it is not an expression or cannot be computed yet, so it is left as is.
function computed(expression, find, depth) {
  // A variable holding an expression that reads itself stops here instead of overflowing the stack.
  if (depth >= MAX_PASSES || !expression.includes('|')) return undefined;
  const names = expressions.names(expression);
  if (!names) return undefined;
  const values = names.map((name) => {
    const value = look(name, find);
    return value === undefined ? undefined : replaceText(text(value), find, depth + 1);
  });
  return expressions.value(expression, values) ?? undefined;
}

function replaceText(input, find, depth = 0) {
  if (typeof input !== 'string') return input;
  let current = input;
  for (let pass = 0; pass < MAX_PASSES && current.includes('{{'); pass += 1) {
    let changed = false;
    current = current.replace(PATTERN, (whole, name) => {
      let value = look(name, find);
      // `null` is a value; only `undefined` means missing.
      if (value === undefined) value = computed(name, find, depth);
      if (value === undefined) return whole;
      changed = true;
      return text(value);
    });
    if (!changed) break;
  }
  return current;
}

// The outermost object is copied, everything inside is changed in place.
function replaceDeep(value, find) {
  if (typeof value === 'string') return replaceText(value, find);
  if (value === null || typeof value !== 'object') return value;
  const out = Array.isArray(value) ? value : shallowCopy(value);
  replaceInside(out, find, new Set([value]));
  return out;
}

// SDK objects must keep their class, so scripts can still call `getPath()` or `toString()` on the result.
function shallowCopy(value) {
  if (!(value instanceof require('#sdk/property').PropertyBase)) return { ...value };
  const out = Object.create(Object.getPrototypeOf(value), Object.getOwnPropertyDescriptors(value));
  out.setParent(value.parent());
  return out;
}

function replaceInside(target, find, seen) {
  if (ArrayBuffer.isView(target)) return;
  for (const key of Object.keys(target)) {
    const item = target[key];
    if (typeof item === 'string') Reflect.set(target, key, replaceText(item, find));
    else if (item !== null && typeof item === 'object' && !seen.has(item)) {
      seen.add(item);
      replaceInside(item, find, seen);
    }
  }
}

module.exports = {
  replaceText,
  replaceDeep,
  setDynamic(lookup) {
    dynamic = lookup;
  },
  setExpressions(native) {
    expressions = native;
  },
};
