const { define, need, bytes } = require('web/idl');
const { CryptoKey } = require('web/crypto/key');
const { SubtleCrypto, subtle } = require('web/crypto/subtle');
const { randomBytes } = native('crypto');

const secret = {};
const INTEGER_ARRAYS = new Set([
  'Int8Array', 'Uint8Array', 'Uint8ClampedArray', 'Int16Array', 'Uint16Array', 'Int32Array', 'Uint32Array',
  'BigInt64Array', 'BigUint64Array',
]);

class Crypto {
  #self = this;

  constructor() {
    if (arguments[0] !== secret) throw new TypeError('Illegal constructor');
  }

  get subtle() { return this.#self && subtle; }

  getRandomValues(array) {
    this.#self;
    need(arguments, 1, 'getRandomValues');
    const view = bytes(array, 'Tham số của getRandomValues');
    if (!ArrayBuffer.isView(array)) throw new TypeError('getRandomValues cần một mảng số nguyên');
    if (!INTEGER_ARRAYS.has(array[Symbol.toStringTag])) {
      throw new DOMException('getRandomValues chỉ nhận mảng số nguyên', 'TypeMismatchError');
    }
    if (view.length > 65536) {
      throw new DOMException('Mỗi lần chỉ lấy được tối đa 65536 byte, đang hỏi ' + view.length, 'QuotaExceededError');
    }
    view.set(randomBytes(view.length));
    return array;
  }

  randomUUID() {
    this.#self;
    const b = randomBytes(16);
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    return b.toHex().replace(/^(.{8})(.{4})(.{4})(.{4})(.{12})$/, '$1-$2-$3-$4-$5');
  }
}
define(Crypto);

module.exports = { Crypto, CryptoKey, SubtleCrypto, crypto: new Crypto(secret) };
