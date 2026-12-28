const { define } = require('web/idl');

const secret = {};
const USAGES = ['encrypt', 'decrypt', 'sign', 'verify', 'deriveKey', 'deriveBits', 'wrapKey', 'unwrapKey'];
let dataOf;

class CryptoKey {
  #type;
  #extractable;
  #algorithm;
  #usages;
  // A symmetric key is raw, a private key PKCS#8, a public key SPKI.
  #data;

  static {
    dataOf = key => key.#data;
  }

  constructor() {
    const [token, type, extractable, algorithm, usages, data] = arguments;
    if (token !== secret) throw new TypeError('Illegal constructor');
    this.#type = type;
    this.#extractable = extractable;
    this.#algorithm = algorithm;
    this.#usages = usages;
    this.#data = data;
  }

  get type() { return this.#type; }
  get extractable() { return this.#extractable; }
  get algorithm() { return this.#algorithm; }
  get usages() { return this.#usages; }
}

const makeKey = (type, extractable, algorithm, usages, data) => {
  const ordered = USAGES.filter(u => usages.includes(u));
  return new CryptoKey(secret, type, type === 'public' || extractable, algorithm, ordered, data);
};

define(CryptoKey, key => makeKey(key.type, key.extractable, key.algorithm, key.usages, dataOf(key)));

module.exports = { CryptoKey, USAGES, makeKey, dataOf };
