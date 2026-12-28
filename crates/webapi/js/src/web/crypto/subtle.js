const { define, need, bytes } = require('web/idl');
const { CryptoKey, USAGES, dataOf } = require('web/crypto/key');
const { dom, normalize, supports } = require('web/crypto/algorithms');
const { aes, hmac, derivation } = require('web/crypto/secret_keys');
const { rsa, ec } = require('web/crypto/key_pairs');
const ops = native('crypto');

const families = {
  'AES-CBC': aes, 'AES-CTR': aes, 'AES-GCM': aes, 'AES-KW': aes, HMAC: hmac, PBKDF2: derivation, HKDF: derivation,
  'RSASSA-PKCS1-v1_5': rsa, 'RSA-PSS': rsa, 'RSA-OAEP': rsa, ECDSA: ec, ECDH: ec,
};
const FORMATS = ['raw', 'pkcs8', 'spki', 'jwk'];

const formatOf = value => {
  const format = `${value}`;
  if (!FORMATS.includes(format)) throw new TypeError('There is no key format "' + format + '"');
  return format;
};

const usagesOf = value => {
  const usages = [...value].map(u => `${u}`);
  const bad = usages.find(u => !USAGES.includes(u));
  if (bad !== undefined) throw new TypeError('There is no usage "' + bad + '"');
  return usages;
};

const keyOf = value => {
  if (!(value instanceof CryptoKey)) throw new TypeError('A CryptoKey is required');
  return value;
};

const authorize = (key, algorithm, usage) => {
  if (key.algorithm.name !== algorithm.name) {
    throw dom('InvalidAccessError', 'A ' + key.algorithm.name + ' key cannot be used for ' + algorithm.name);
  }
  if (!key.usages.includes(usage)) throw dom('InvalidAccessError', 'This key does not allow ' + usage);
};

const requireType = (key, type) => {
  if (key.type !== type) throw dom('InvalidAccessError', 'This operation needs a ' + type + ' key, not a ' + key.type + ' key');
};

const signing = (algorithm, key) => [algorithm.name, (algorithm.hash ?? key.algorithm.hash).name, algorithm.saltLength ?? 0, dataOf(key)];

const crypt = (encrypting, algorithm, key, data) => {
  const secret = dataOf(key);
  switch (algorithm.name) {
    case 'AES-CBC':
      return ops.aesCbc(encrypting, secret, algorithm.iv, data);
    case 'AES-CTR':
      return ops.aesCtr(secret, algorithm.counter, algorithm.length, data);
    case 'AES-GCM':
      return ops.aesGcm(encrypting, secret, algorithm.iv, algorithm.additionalData ?? new Uint8Array(), algorithm.tagLength ?? 128, data);
    default:
      requireType(key, encrypting ? 'public' : 'private');
      return ops.rsaOaep(encrypting, key.algorithm.hash.name, algorithm.label ?? new Uint8Array(), secret, data);
  }
};

const derive = (algorithm, key, length) => {
  if (algorithm.name === 'ECDH') {
    const peer = algorithm.public;
    requireType(key, 'private');
    requireType(peer, 'public');
    if (peer.algorithm.name !== 'ECDH' || peer.algorithm.namedCurve !== key.algorithm.namedCurve) {
      throw dom('InvalidAccessError', 'The two ECDH keys must use the same curve');
    }
    const shared = ops.ecdh(dataOf(key), dataOf(peer));
    if (length === null) return shared;
    const size = Math.ceil(length / 8);
    if (size > shared.length) throw dom('OperationError', 'At most ' + shared.length * 8 + ' bits can be derived');
    const out = shared.slice(0, size);
    if (length % 8) out[size - 1] &= 0xff << (8 - (length % 8));
    return out;
  }
  if (length === null || length % 8) throw dom('OperationError', 'The number of bits to derive must be a multiple of 8');
  const secret = dataOf(key), hash = algorithm.hash.name;
  if (algorithm.name === 'HKDF') return ops.hkdf(hash, secret, algorithm.salt, algorithm.info, length / 8);
  return ops.pbkdf2(hash, secret, algorithm.salt, algorithm.iterations, length / 8);
};

const importKey = (format, input, algorithm, extractable, usages) => families[algorithm.name].importKey(format, input, algorithm, extractable, usages);

const exportKey = (format, key) => {
  normalize('exportKey', key.algorithm.name);
  if (!key.extractable) throw dom('InvalidAccessError', 'This key cannot be exported');
  return families[key.algorithm.name].exportKey(format, key);
};

const copy = value => bytes(value).slice();

const token = {};

class SubtleCrypto {
  #self = this;

  constructor() {
    if (arguments[0] !== token) throw new TypeError('Illegal constructor');
  }

  async digest(algorithm, data) {
    this.#self;
    need(arguments, 2, 'digest');
    const { name } = normalize('digest', algorithm);
    return ops.digest(name, copy(data)).buffer;
  }

  async sign(algorithm, key, data) {
    this.#self;
    need(arguments, 3, 'sign');
    const alg = normalize('sign', algorithm), input = copy(data);
    authorize(keyOf(key), alg, 'sign');
    if (alg.name === 'HMAC') return ops.hmac(key.algorithm.hash.name, dataOf(key), input).buffer;
    requireType(key, 'private');
    return ops.sign(...signing(alg, key), input).buffer;
  }

  async verify(algorithm, key, signature, data) {
    this.#self;
    need(arguments, 4, 'verify');
    const alg = normalize('verify', algorithm), given = copy(signature), input = copy(data);
    authorize(keyOf(key), alg, 'verify');
    if (alg.name === 'HMAC') return ops.same(ops.hmac(key.algorithm.hash.name, dataOf(key), input), given);
    requireType(key, 'public');
    return ops.verify(...signing(alg, key), given, input);
  }

  async encrypt(algorithm, key, data) {
    this.#self;
    need(arguments, 3, 'encrypt');
    const alg = normalize('encrypt', algorithm), input = copy(data);
    authorize(keyOf(key), alg, 'encrypt');
    return crypt(true, alg, key, input).buffer;
  }

  async decrypt(algorithm, key, data) {
    this.#self;
    need(arguments, 3, 'decrypt');
    const alg = normalize('decrypt', algorithm), input = copy(data);
    authorize(keyOf(key), alg, 'decrypt');
    return crypt(false, alg, key, input).buffer;
  }

  async generateKey(algorithm, extractable, keyUsages) {
    this.#self;
    need(arguments, 3, 'generateKey');
    const usages = usagesOf(keyUsages), alg = normalize('generateKey', algorithm);
    return families[alg.name].generateKey(alg, Boolean(extractable), usages);
  }

  async importKey(format, keyData, algorithm, extractable, keyUsages) {
    this.#self;
    need(arguments, 5, 'importKey');
    const kind = formatOf(format), usages = usagesOf(keyUsages);
    const isObject = keyData !== null && typeof keyData === 'object';
    if (kind === 'jwk' && (!isObject || ArrayBuffer.isView(keyData) || keyData instanceof ArrayBuffer)) {
      throw new TypeError('The jwk format needs an object');
    }
    const input = kind === 'jwk' ? { ...keyData } : copy(keyData);
    return importKey(kind, input, normalize('importKey', algorithm), Boolean(extractable), usages);
  }

  async exportKey(format, key) {
    this.#self;
    need(arguments, 2, 'exportKey');
    return exportKey(formatOf(format), keyOf(key));
  }

  async deriveBits(algorithm, baseKey, length = null) {
    this.#self;
    need(arguments, 2, 'deriveBits');
    const alg = normalize('deriveBits', algorithm);
    authorize(keyOf(baseKey), alg, 'deriveBits');
    return derive(alg, baseKey, length === null ? null : length >>> 0).buffer;
  }

  async deriveKey(algorithm, baseKey, derivedKeyType, extractable, keyUsages) {
    this.#self;
    need(arguments, 5, 'deriveKey');
    const usages = usagesOf(keyUsages), alg = normalize('deriveBits', algorithm);
    const target = normalize('importKey', derivedKeyType), sized = normalize('getKeyLength', derivedKeyType);
    authorize(keyOf(baseKey), alg, 'deriveKey');
    const secret = derive(alg, baseKey, families[sized.name].keyLength(sized));
    return importKey('raw', secret, target, Boolean(extractable), usages);
  }

  async wrapKey(format, key, wrappingKey, wrapAlgorithm) {
    this.#self;
    need(arguments, 4, 'wrapKey');
    const kind = formatOf(format), direct = supports('wrapKey', wrapAlgorithm);
    const alg = normalize(direct ? 'wrapKey' : 'encrypt', wrapAlgorithm);
    authorize(keyOf(wrappingKey), alg, 'wrapKey');
    let data = exportKey(kind, keyOf(key));
    if (kind === 'jwk') {
      const json = JSON.stringify(data);
      // AES-KW can only wrap multiples of 8 bytes. JSON allows trailing spaces.
      data = native('encoding').encode(direct ? json.padEnd(Math.ceil(json.length / 8) * 8) : json);
    } else {
      data = new Uint8Array(data);
    }
    return (direct ? ops.aesKw(true, dataOf(wrappingKey), data) : crypt(true, alg, wrappingKey, data)).buffer;
  }

  async unwrapKey(format, wrappedKey, unwrappingKey, unwrapAlgorithm, unwrappedKeyAlgorithm, extractable, keyUsages) {
    this.#self;
    need(arguments, 7, 'unwrapKey');
    const kind = formatOf(format), input = copy(wrappedKey), direct = supports('unwrapKey', unwrapAlgorithm);
    const alg = normalize(direct ? 'unwrapKey' : 'decrypt', unwrapAlgorithm);
    const target = normalize('importKey', unwrappedKeyAlgorithm), usages = usagesOf(keyUsages);
    authorize(keyOf(unwrappingKey), alg, 'unwrapKey');
    let data = direct ? ops.aesKw(false, dataOf(unwrappingKey), input) : crypt(false, alg, unwrappingKey, input);
    if (kind === 'jwk') {
      try {
        data = JSON.parse(native('encoding').decoder('utf-8', true, false)[1](data, false));
      } catch {
        throw dom('DataError', 'The unwrapped data is not a JWK');
      }
      if (data === null || typeof data !== 'object') throw dom('DataError', 'The unwrapped data is not a JWK');
    }
    return importKey(kind, data, target, Boolean(extractable), usages);
  }
}
define(SubtleCrypto);

module.exports = { SubtleCrypto, subtle: new SubtleCrypto(token) };
