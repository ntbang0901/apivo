const { bytes } = require('web/idl');
const { CryptoKey } = require('web/crypto/key');

const dom = (name, message) => new DOMException(message, name);

const integer = max => (value, name) => {
  const n = Number(value);
  if (!(n > -1 && n < max + 1)) throw new TypeError(name + ' phải là số nguyên từ 0 đến ' + max);
  return Math.trunc(n);
};
const u8 = integer(255), u16 = integer(65535), u32 = integer(4294967295);
const text = value => `${value}`;
// Chép ra, vì script có thể sửa mảng của mình trong lúc chờ Promise.
const data = (value, name) => bytes(value, name).slice();
const bigInteger = (value, name) => {
  if (!(value instanceof Uint8Array)) throw new TypeError(name + ' phải là Uint8Array');
  return value.slice();
};
const hash = value => normalize('digest', value);
const publicKey = (value, name) => {
  if (!(value instanceof CryptoKey)) throw new TypeError(name + ' phải là CryptoKey');
  return value;
};

// Dấu ? ở cuối tên là tham số không bắt buộc.
const rsaKey = { modulusLength: u32, publicExponent: bigInteger, hash };
const SIGNERS = { 'RSASSA-PKCS1-v1_5': {}, 'RSA-PSS': { saltLength: u32 }, ECDSA: { hash }, HMAC: {} };
const CIPHERS = {
  'RSA-OAEP': { 'label?': data },
  'AES-CBC': { iv: data },
  'AES-CTR': { counter: data, length: u8 },
  'AES-GCM': { iv: data, 'additionalData?': data, 'tagLength?': u8 },
};
const SYMMETRIC = ['AES-CBC', 'AES-CTR', 'AES-GCM', 'AES-KW'];
const RSA = ['RSASSA-PKCS1-v1_5', 'RSA-PSS', 'RSA-OAEP'];
const EC = ['ECDSA', 'ECDH'];
const each = (names, params) => Object.fromEntries(names.map(name => [name, params]));

const operations = {
  digest: each(['SHA-1', 'SHA-256', 'SHA-384', 'SHA-512'], {}),
  sign: SIGNERS,
  verify: SIGNERS,
  encrypt: CIPHERS,
  decrypt: CIPHERS,
  wrapKey: { 'AES-KW': {} },
  unwrapKey: { 'AES-KW': {} },
  generateKey: {
    ...each(RSA, rsaKey),
    ...each(EC, { namedCurve: text }),
    ...each(SYMMETRIC, { length: u16 }),
    HMAC: { hash, 'length?': u32 },
  },
  importKey: {
    ...each(RSA, { hash }),
    ...each(EC, { namedCurve: text }),
    ...each(SYMMETRIC, {}),
    HMAC: { hash, 'length?': u32 },
    PBKDF2: {},
    HKDF: {},
  },
  exportKey: each([...RSA, ...EC, ...SYMMETRIC, 'HMAC'], {}),
  deriveBits: {
    ECDH: { public: publicKey },
    HKDF: { hash, salt: data, info: data },
    PBKDF2: { hash, salt: data, iterations: u32 },
  },
  getKeyLength: { ...each(SYMMETRIC, { length: u16 }), HMAC: { hash, 'length?': u32 }, HKDF: {}, PBKDF2: {} },
};

/// Đổi tham số algorithm của script thành object với tên chuẩn và các tham số đã kiểm tra kiểu.
const normalize = (operation, algorithm) => {
  const given = algorithm !== null && typeof algorithm === 'object' ? algorithm : { name: algorithm };
  if (given.name === undefined) throw new TypeError('Thuật toán thiếu name');
  const wanted = text(given.name);
  const table = operations[operation];
  const name = Object.keys(table).find(n => n.toLowerCase() === wanted.toLowerCase());
  if (!name) throw dom('NotSupportedError', 'Không hỗ trợ thuật toán "' + wanted + '" cho ' + operation);
  const out = { name };
  for (const [member, convert] of Object.entries(table[name])) {
    const key = member.replace('?', '');
    if (given[key] !== undefined) out[key] = convert(given[key], key);
    else if (key === member) throw new TypeError('Thuật toán ' + name + ' thiếu ' + key);
  }
  return out;
};

const supports = (operation, algorithm) => {
  const name = algorithm !== null && typeof algorithm === 'object' ? algorithm.name : algorithm;
  return Object.keys(operations[operation]).some(n => n.toLowerCase() === text(name).toLowerCase());
};

module.exports = { dom, normalize, supports };
