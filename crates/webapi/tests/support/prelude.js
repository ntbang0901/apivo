// Helpers shared by the test cases. They run both in Node (to generate fixtures) and in QuickJS
// (when testing), so they use none of the objects under test: those objects' errors would hide
// themselves.
function hex(v) {
  const u = v instanceof ArrayBuffer ? new Uint8Array(v) : new Uint8Array(v.buffer, v.byteOffset, v.byteLength);
  let s = '';
  for (let i = 0; i < u.length; i++) s += (u[i] < 16 ? '0' : '') + u[i].toString(16);
  return s;
}
function unhex(s) {
  const u = new Uint8Array(s.length / 2);
  for (let i = 0; i < u.length; i++) u[i] = parseInt(s.slice(i * 2, i * 2 + 2), 16);
  return u;
}
function utf8(s) {
  return unhex(encodeURIComponent(s).replace(/%([0-9A-F]{2})|([^%])/g, (_, h, c) => h ?? c.charCodeAt(0).toString(16).padStart(2, '0')));
}
function text(v) {
  return decodeURIComponent(hex(v).replace(/../g, '%$&'));
}
const B64 = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_';
function b64u(h) {
  const u = unhex(h);
  let s = '';
  for (let i = 0; i < u.length; i += 3) {
    const n = (u[i] << 16) | ((u[i + 1] ?? 0) << 8) | (u[i + 2] ?? 0);
    s += (B64[n >> 18] + B64[(n >> 12) & 63] + B64[(n >> 6) & 63] + B64[n & 63]).slice(0, Math.min(4, u.length - i + 1));
  }
  return s;
}
function unb64u(s) {
  const out = [];
  let n = 0, bits = 0;
  for (const c of s) {
    n = ((n << 6) | B64.indexOf(c)) & 0xffffff;
    bits += 6;
    if (bits >= 8) { bits -= 8; out.push((n >> bits) & 255); }
  }
  return new Uint8Array(out);
}
function aes(key, name) {
  return crypto.subtle.importKey('raw', unhex(key), name, false, ['encrypt', 'decrypt']);
}
function codes(s) {
  return Array.from({ length: s.length }, (_, i) => s.charCodeAt(i).toString(16)).join(' ');
}
function join(chunks) {
  const out = new Uint8Array(chunks.reduce((n, c) => n + c.length, 0));
  let at = 0;
  for (const c of chunks) { out.set(c, at); at += c.length; }
  return out;
}
async function collect(stream) {
  const reader = stream.getReader(), out = [];
  for (;;) { const { value, done } = await reader.read(); if (done) return out; out.push(value); }
}
// A true/false is included to show at once whether the result matches the value in the standard,
// not only Node.
function is(actual, expected) {
  return [actual, actual === expected];
}
async function fail(fn) {
  try { await fn(); } catch (e) {
    if (!(e instanceof Error)) return 'threw ' + show(e);
    return e instanceof DOMException ? 'DOMException ' + e.name + ' ' + e.code : e.name;
  }
  return 'no error';
}
function parts(u) {
  return ['href', 'origin', 'protocol', 'username', 'password', 'host', 'hostname', 'port', 'pathname', 'search', 'hash'].map(k => u[k]);
}
function show(v, seen = []) {
  if (typeof v === 'string') return JSON.stringify(v);
  if (typeof v === 'bigint') return v + 'n';
  if (Object.is(v, -0)) return '-0';
  if (typeof v === 'function') return '[function]';
  if (v === null || typeof v !== 'object') return String(v);
  if (seen.includes(v)) return '[circular]';
  const next = [...seen, v], tag = Object.prototype.toString.call(v).slice(8, -1);
  if (Array.isArray(v)) return '[' + Array.from({ length: v.length }, (_, i) => (i in v ? show(v[i], next) : '<hole>')).join(', ') + ']';
  if (v instanceof Error) return tag + ' ' + v.name + ': ' + v.message;
  if (v instanceof ArrayBuffer || ArrayBuffer.isView(v)) return tag + '<' + hex(v) + '>';
  if (v instanceof Date) return 'Date ' + v.getTime();
  if (v instanceof RegExp) return String(v);
  if (v instanceof Map) return 'Map{' + [...v].map(([k, x]) => show(k, next) + ' => ' + show(x, next)).join(', ') + '}';
  if (v instanceof Set) return 'Set{' + [...v].map(x => show(x, next)).join(', ') + '}';
  // The standard does not fix the order of these two keys in the result of next() and read(), and
  // engines differ.
  const keys = Object.keys(v).sort().join() === 'done,value' ? ['value', 'done'] : Object.keys(v);
  return (tag === 'Object' ? '' : tag + ' ') + '{' + keys.map(k => k + ': ' + show(v[k], next)).join(', ') + '}';
}
