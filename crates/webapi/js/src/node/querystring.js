const vendor = require('vendor/querystring');
const { decoder } = native('encoding');

// Parts that are not %XX are kept as they are instead of failing, because real data often has a
// lone %.
const unescape = text => `${text}`.replace(/(?:%[0-9a-f]{2})+/gi, run => {
  const bytes = Uint8Array.from(run.slice(1).split('%'), hex => parseInt(hex, 16));
  return decoder('utf-8', false, true)[1](bytes, false);
});

const parse = (text, separator, equals, options) => {
  const out = Object.create(null);
  if (typeof text !== 'string' || !text) return out;
  const decode = typeof options?.decodeURIComponent === 'function' ? options.decodeURIComponent : module.exports.unescape;
  const read = part => {
    const plain = part.replace(/\+/g, ' ');
    try {
      return decode(plain);
    } catch {
      return unescape(plain);
    }
  };
  const eq = equals ? `${equals}` : '=';
  const limit = typeof options?.maxKeys === 'number' ? options.maxKeys : 1000;
  const parts = text.split(separator ? `${separator}` : '&');
  for (const part of limit > 0 ? parts.slice(0, limit) : parts) {
    if (!part) continue;
    const at = part.indexOf(eq);
    const key = read(at < 0 ? part : part.slice(0, at));
    const value = at < 0 ? '' : read(part.slice(at + eq.length));
    if (!(key in out)) out[key] = value;
    else if (Array.isArray(out[key])) out[key].push(value);
    else out[key] = [out[key], value];
  }
  return out;
};

module.exports = { ...vendor, escape: encodeURIComponent, unescape, parse, decode: parse };
