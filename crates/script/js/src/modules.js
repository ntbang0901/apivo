// The scripts' require(). Every module sits in one global object so other crates can add to it.
const cryptoParts = {
  core: (C) => C,
  'cipher-core': (C) => C,
  'x64-core': (C) => C,
  'lib-typedarrays': (C) => C.lib.WordArray,
  md5: (C) => C.MD5,
  sha1: (C) => C.SHA1,
  sha224: (C) => C.SHA224,
  sha256: (C) => C.SHA256,
  sha384: (C) => C.SHA384,
  sha512: (C) => C.SHA512,
  sha3: (C) => C.SHA3,
  ripemd160: (C) => C.RIPEMD160,
  'hmac-md5': (C) => C.HmacMD5,
  'hmac-sha1': (C) => C.HmacSHA1,
  'hmac-sha224': (C) => C.HmacSHA224,
  'hmac-sha256': (C) => C.HmacSHA256,
  'hmac-sha384': (C) => C.HmacSHA384,
  'hmac-sha512': (C) => C.HmacSHA512,
  'hmac-sha3': (C) => C.HmacSHA3,
  'hmac-ripemd160': (C) => C.HmacRIPEMD160,
  pbkdf2: (C) => C.PBKDF2,
  evpkdf: (C) => C.EvpKDF,
  aes: (C) => C.AES,
  tripledes: (C) => C.TripleDES,
  rc4: (C) => C.RC4,
  rabbit: (C) => C.Rabbit,
  'rabbit-legacy': (C) => C.RabbitLegacy,
  'enc-hex': (C) => C.enc.Hex,
  'enc-latin1': (C) => C.enc.Latin1,
  'enc-utf8': (C) => C.enc.Utf8,
  'enc-utf16': (C) => C.enc.Utf16,
  'enc-base64': (C) => C.enc.Base64,
  'format-hex': (C) => C.format.Hex,
  'format-openssl': (C) => C.format.OpenSSL,
  'mode-cfb': (C) => C.mode.CFB,
  'mode-ctr': (C) => C.mode.CTR,
  'mode-ctr-gladman': (C) => C.mode.CTRGladman,
  'mode-ofb': (C) => C.mode.OFB,
  'mode-ecb': (C) => C.mode.ECB,
  'pad-pkcs7': (C) => C.pad.Pkcs7,
  'pad-ansix923': (C) => C.pad.AnsiX923,
  'pad-iso10126': (C) => C.pad.Iso10126,
  'pad-iso97971': (C) => C.pad.Iso97971,
  'pad-zeropadding': (C) => C.pad.ZeroPadding,
  'pad-nopadding': (C) => C.pad.NoPadding,
};

// Name for require -> file name in js/vendor.
const vendor = {
  ajv: 'ajv',
  backbone: 'backbone',
  cheerio: 'cheerio',
  'crypto-js': 'crypto-js',
  'csv-parse/lib/sync': 'csv-parse',
  lodash: 'lodash',
  moment: 'moment',
  tv4: 'tv4',
  xml2js: 'xml2js',
};

const ignore = () => undefined;
const silent = { log: ignore, info: ignore, warn: ignore, error: ignore, debug: ignore };

function createModules(native, registryName, timers) {
  const cache = new Map();
  const registry = Object.create(null);

  const loadVendor = (file) => {
    const key = `vendor/${file}`;
    if (!cache.has(key)) {
      const module = { exports: {} };
      // A few old libraries treat `this` as the place to attach results.
      native.load(key).call(module.exports, module, module.exports, vendorRequire, silent);
      cache.set(key, module.exports);
    }
    return cache.get(key);
  };

  function userRequire(name) {
    if (cache.has(name)) return cache.get(name);
    const factory = Object.hasOwn(registry, name) ? registry[name] : undefined;
    if (typeof factory !== 'function') {
      throw Object.assign(new Error(`Cannot find module '${name}'`), { code: 'MODULE_NOT_FOUND' });
    }
    const module = { exports: {} };
    factory(module, module.exports, userRequire);
    cache.set(name, module.exports);
    return module.exports;
  }

  // Backbone needs underscore; lodash has all the functions it calls.
  const vendorRequire = (name) => {
    if (name === 'host:random-word') return native.randomWord;
    return userRequire(name === 'underscore' ? 'lodash' : name);
  };

  const provide = (name, make) => {
    registry[name] = (module) => {
      module.exports = make();
    };
  };
  for (const [name, file] of Object.entries(vendor)) provide(name, () => loadVendor(file));
  for (const [part, pick] of Object.entries(cryptoParts)) provide(`crypto-js/${part}`, () => pick(loadVendor('crypto-js')));
  provide('chai', () => require('#expect').chai());
  provide('postman-collection', () => require('#sdk/index'));
  provide('uuid', () => {
    const { uuid } = require('#random');
    const v4 = () => uuid();
    return Object.assign(v4, { v4 });
  });
  const base64 = (convert, problem) => (text) => {
    const out = convert(String(text).toWellFormed());
    if (out !== undefined) return out;
    throw Object.assign(new Error(problem), { name: 'InvalidCharacterError' });
  };
  provide('atob', () => base64(native.atob, 'the string given to atob is not base64'));
  provide('btoa', () => base64(native.btoa, 'btoa only takes characters from 0 to 255; encode other text as UTF-8 first'));
  provide('json', () => ({ parse: require('#json').parseJson, stringify: JSON.stringify }));
  provide('timers', () => ({ ...timers }));

  Object.defineProperty(globalThis, registryName, { value: registry, configurable: true });
  return { userRequire, loadVendor };
}

module.exports = { createModules };
