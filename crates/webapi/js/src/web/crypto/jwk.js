const { dom } = require('web/crypto/algorithms');

const { fromBase64: decode } = Uint8Array;
const { toBase64: encode } = Uint8Array.prototype;

const fromBase64 = (value, name) => {
  if (typeof value !== 'string' || /[^A-Za-z0-9_-]/.test(value)) throw dom('DataError', 'JWK thiếu hoặc sai trường ' + name);
  try {
    return decode.call(Uint8Array, value, { alphabet: 'base64url' });
  } catch {
    throw dom('DataError', 'JWK có trường ' + name + ' không phải base64url');
  }
};

const toBase64 = data => encode.call(data, { alphabet: 'base64url', omitPadding: true });

const checkUsages = (usages, allowed) => {
  const bad = usages.find(u => !allowed.includes(u));
  if (bad) throw dom('SyntaxError', 'Loại khóa này không dùng cho "' + bad + '" được');
};

/// alg là null khi JWK của loại khóa này không ràng buộc alg.
const checkJwk = (jwk, use, alg, extractable, usages) => {
  if (alg !== null && jwk.alg !== undefined && jwk.alg !== alg) {
    throw dom('DataError', 'JWK ghi alg "' + jwk.alg + '" nhưng thuật toán cần "' + alg + '"');
  }
  if (usages.length && jwk.use !== undefined && jwk.use !== use) throw dom('DataError', 'JWK có use không phù hợp');
  if (jwk.key_ops !== undefined) {
    if (!Array.isArray(jwk.key_ops) || new Set(jwk.key_ops).size !== jwk.key_ops.length) throw dom('DataError', 'JWK có key_ops sai');
    if (!usages.every(u => jwk.key_ops.includes(u))) throw dom('DataError', 'key_ops của JWK thiếu usage đang xin');
  }
  if (jwk.ext === false && extractable) throw dom('DataError', 'JWK không cho phép xuất khóa');
};

module.exports = { fromBase64, toBase64, checkUsages, checkJwk };
