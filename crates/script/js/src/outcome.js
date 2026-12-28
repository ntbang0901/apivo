// Gathers a script's result into JSON for Rust. Whatever the script did not touch is left out, to keep the original.
const { encode } = require('#inspect');
const { plain } = require('#sdk/property');
const { urlJson, headerList, headerJson, bodyJson } = require('#requests');

const PARTS = ['url', 'method', 'header', 'body', 'auth'];

function requestParts(request, typed) {
  // Assigning `pm.request.header` replaces the whole list, although the list in use is at `headers`.
  const headers = headerList(Object.hasOwn(request, 'header') ? request.header : request.headers);
  const known = typed ?? new Set(headers);
  const out = {
    url: request.url ? urlJson(request.url) : '',
    method: request.method ? String(request.method).toUpperCase() : 'GET',
    header: headerJson(headers, known),
    body: bodyJson(request.body),
    auth: request.auth ? plain(request.auth) : undefined,
  };
  for (const part of PARTS) out[part] = JSON.stringify(out[part]);
  return { ...out, typed: known };
}

// A part that comes out undefined keeps the old value in the request. Only `body` assigned undefined and `auth` assigned
// empty work like that; other parts assigned empty lose the old value.
function changedRequest(state, original) {
  if (!state.request) return undefined;
  const before = state.requestBefore;
  const after = requestParts(state.request, before.typed);
  const changed = PARTS.filter((part) => after[part] !== undefined && after[part] !== before[part]);
  if (!changed.length) return undefined;
  const out = typeof original === 'string' ? { url: original } : { ...original };
  for (const part of changed) out[part] = JSON.parse(after[part]);
  return out;
}

// The JSON reader on the Rust side rejects the whole result when a value is nested more than 128 levels.
const MAX_DEPTH = 100;

function isDeeperThan(depth, value) {
  if (value === null || typeof value !== 'object') return false;
  return depth === 0 || Object.values(value).some((inner) => isDeeperThan(depth - 1, inner));
}

function jsonValue(value) {
  if (value === undefined || typeof value === 'function') return null;
  try {
    const plainValue = JSON.parse(JSON.stringify(value) ?? 'null');
    if (!isDeeperThan(MAX_DEPTH, plainValue)) return plainValue;
  } catch {
    // There is a BigInt or a circular object.
  }
  // A readable version beats losing the whole run.
  return encode(value, { values: Infinity, text: Infinity });
}

// Only the names the script set, unset or cleared. Direct edits to an object taken out are dropped.
function changedScopes(scopes) {
  const out = {};
  for (const [name, scope] of scopes.made) {
    if (name === 'data' || !scope.changed.size) continue;
    const left = new Map([...scope.changed].map((key) => [key, []]));
    for (const variable of scope.values.members) {
      if (!variable.disabled) left.get(String(variable.key))?.push(savedVariable(name, variable));
    }
    out[name] = [...left];
  }
  return out;
}

function savedVariable(scope, variable) {
  const key = String(variable.key);
  // Local variables do not leave this request, so undefined stays undefined in later scripts.
  if (scope === 'local' && variable.value === undefined) return { key, value: '', type: 'undefined' };
  return { key, value: jsonValue(valueToSave(scope, variable)) };
}

const valueToSave = (scope, variable) => (scope === 'collection' ? typedValue(variable) : variable.value);

// The type of a collection variable stays for later scripts, so the value is saved in that type.
function typedValue({ type, value }) {
  if (type === 'string') return String(value ?? null);
  if (type === 'number') return Number(value) || 0;
  if (type === 'boolean') return Boolean(value);
  if (type === 'array' || type === 'object') return typeof value === 'string' ? value : JSON.stringify(value ?? null);
  return value;
}

module.exports = { requestParts, changedRequest, changedScopes, valueToSave, isDeeperThan, MAX_DEPTH };
