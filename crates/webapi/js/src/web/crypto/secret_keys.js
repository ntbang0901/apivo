// Khóa đối xứng: AES, HMAC, và "khóa" chỉ để dẫn xuất của PBKDF2 và HKDF.
const { makeKey, dataOf } = require('web/crypto/key');
const { dom } = require('web/crypto/algorithms');
const { checkUsages, checkJwk, fromBase64, toBase64 } = require('web/crypto/jwk');
const { randomBytes } = native('crypto');

const AES_USAGES = ['encrypt', 'decrypt', 'wrapKey', 'unwrapKey'];
const BLOCK_BITS = { 'SHA-1': 512, 'SHA-256': 512, 'SHA-384': 1024, 'SHA-512': 1024 };

const jwkName = algorithm => {
  if (algorithm.name === 'HMAC') return algorithm.hash.name.replace('SHA-', 'HS');
  return 'A' + algorithm.length + algorithm.name.slice(4);
};

const importSecret = (format, input, algorithm, extractable, usages, allowed, finish) => {
  checkUsages(usages, allowed);
  if (format !== 'raw' && format !== 'jwk') throw dom('NotSupportedError', algorithm.name + ' không có định dạng ' + format);
  if (!usages.length) throw dom('SyntaxError', 'Khóa phải có ít nhất một usage');
  let data = input;
  if (format === 'jwk') {
    if (input.kty !== 'oct') throw dom('DataError', 'JWK phải có kty là "oct"');
    data = fromBase64(input.k, 'k');
  }
  const full = finish(data);
  if (format === 'jwk') checkJwk(input, algorithm.name === 'HMAC' ? 'sig' : 'enc', jwkName(full), extractable, usages);
  return makeKey('secret', extractable, full, usages, data);
};

const exportSecret = (format, key) => {
  const data = dataOf(key);
  if (format === 'raw') return data.slice().buffer;
  if (format !== 'jwk') throw dom('NotSupportedError', key.algorithm.name + ' không có định dạng ' + format);
  return { key_ops: [...key.usages], ext: key.extractable, alg: jwkName(key.algorithm), kty: 'oct', k: toBase64(data) };
};

const aes = {
  importKey: (format, input, algorithm, extractable, usages) => {
    const allowed = algorithm.name === 'AES-KW' ? AES_USAGES.slice(2) : AES_USAGES;
    return importSecret(format, input, algorithm, extractable, usages, allowed, data => {
      if (![16, 24, 32].includes(data.length)) throw dom('DataError', 'Khóa AES phải dài 128, 192 hoặc 256 bit');
      return { name: algorithm.name, length: data.length * 8 };
    });
  },
  generateKey: (algorithm, extractable, usages) => {
    checkUsages(usages, algorithm.name === 'AES-KW' ? AES_USAGES.slice(2) : AES_USAGES);
    const length = aes.keyLength(algorithm);
    if (!usages.length) throw dom('SyntaxError', 'Khóa phải có ít nhất một usage');
    return makeKey('secret', extractable, { name: algorithm.name, length }, usages, randomBytes(length / 8));
  },
  keyLength: ({ length }) => {
    if (![128, 192, 256].includes(length)) throw dom('OperationError', 'Khóa AES phải dài 128, 192 hoặc 256 bit');
    return length;
  },
  exportKey: exportSecret,
};

const hmac = {
  importKey: (format, input, algorithm, extractable, usages) =>
    importSecret(format, input, algorithm, extractable, usages, ['sign', 'verify'], data => {
      const bits = data.length * 8, length = algorithm.length ?? bits;
      if (!bits) throw dom('DataError', 'Khóa HMAC không được rỗng');
      if (length > bits || length <= bits - 8) throw dom('DataError', 'length không khớp độ dài khóa');
      return { name: 'HMAC', length, hash: algorithm.hash };
    }),
  generateKey: (algorithm, extractable, usages) => {
    checkUsages(usages, ['sign', 'verify']);
    const length = hmac.keyLength(algorithm);
    if (!usages.length) throw dom('SyntaxError', 'Khóa phải có ít nhất một usage');
    const data = randomBytes(Math.ceil(length / 8));
    return makeKey('secret', extractable, { name: 'HMAC', length, hash: algorithm.hash }, usages, data);
  },
  keyLength: ({ length, hash }) => {
    if (length === 0) throw dom('OperationError', 'Khóa HMAC không được rỗng');
    return length ?? BLOCK_BITS[hash.name];
  },
  exportKey: exportSecret,
};

const derivation = {
  importKey: (format, input, algorithm, extractable, usages) => {
    checkUsages(usages, ['deriveKey', 'deriveBits']);
    if (format !== 'raw') throw dom('NotSupportedError', algorithm.name + ' chỉ nhận định dạng raw');
    if (extractable) throw dom('SyntaxError', 'Khóa ' + algorithm.name + ' phải có extractable là false');
    if (!usages.length) throw dom('SyntaxError', 'Khóa phải có ít nhất một usage');
    return makeKey('secret', false, { name: algorithm.name }, usages, input);
  },
  keyLength: () => null,
};

module.exports = { aes, hmac, derivation };
