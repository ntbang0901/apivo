const { dom } = require('web/crypto/algorithms');

const { fromBase64: decode } = Uint8Array;
const { toBase64: encode } = Uint8Array.prototype;

const fromBase64 = (value, name) => {
  if (typeof value !== 'string' || /[^A-Za-z0-9_-]/.test(value)) throw dom('DataError', 'The JWK field ' + name + ' is missing or invalid');
  try {
    return decode.call(Uint8Array, value, { alphabet: 'base64url' });
  } catch {
    throw dom('DataError', 'The JWK field ' + name + ' is not base64url');
  }
};

const toBase64 = data => encode.call(data, { alphabet: 'base64url', omitPadding: true });

const checkUsages = (usages, allowed) => {
  const bad = usages.find(u => !allowed.includes(u));
  if (bad) throw dom('SyntaxError', 'This kind of key cannot be used for "' + bad + '"');
};

/// alg is null when a JWK of this key type does not constrain alg.
const checkJwk = (jwk, use, alg, extractable, usages) => {
  if (alg !== null && jwk.alg !== undefined && jwk.alg !== alg) {
    throw dom('DataError', 'The JWK has alg "' + jwk.alg + '" but the algorithm needs "' + alg + '"');
  }
  if (usages.length && jwk.use !== undefined && jwk.use !== use) throw dom('DataError', 'The JWK use does not match');
  if (jwk.key_ops !== undefined) {
    if (!Array.isArray(jwk.key_ops) || new Set(jwk.key_ops).size !== jwk.key_ops.length) throw dom('DataError', 'The JWK key_ops is invalid');
    if (!usages.every(u => jwk.key_ops.includes(u))) throw dom('DataError', 'The JWK key_ops lacks a requested usage');
  }
  if (jwk.ext === false && extractable) throw dom('DataError', 'The JWK does not allow the key to be exported');
};

module.exports = { fromBase64, toBase64, checkUsages, checkJwk };
