// RSA and elliptic curve key pairs.
const { makeKey, dataOf } = require('web/crypto/key');
const { dom } = require('web/crypto/algorithms');
const { checkUsages, checkJwk, fromBase64, toBase64 } = require('web/crypto/jwk');
const keys = native('crypto_keys');

const RSA_PRIVATE = ['d', 'p', 'q', 'dp', 'dq', 'qi'];
const CURVES = ['P-256', 'P-384', 'P-521'];

// Usages of the public and private halves.
const USAGES = {
  'RSASSA-PKCS1-v1_5': [['verify'], ['sign']],
  'RSA-PSS': [['verify'], ['sign']],
  'RSA-OAEP': [['encrypt', 'wrapKey'], ['decrypt', 'unwrapKey']],
  ECDSA: [['verify'], ['sign']],
  ECDH: [[], ['deriveKey', 'deriveBits']],
};

const rsaJwkName = ({ name, hash }) => {
  const bits = hash.name.slice(4);
  if (name === 'RSA-OAEP') return bits === '1' ? 'RSA-OAEP' : 'RSA-OAEP-' + bits;
  return (name === 'RSA-PSS' ? 'PS' : 'RS') + bits;
};

const isPrivate = (format, input) => format === 'pkcs8' || (format === 'jwk' && input.d !== undefined);

const checkImport = (algorithm, priv, usages) => {
  checkUsages(usages, USAGES[algorithm.name][priv ? 1 : 0]);
  if (priv && !usages.length) throw dom('SyntaxError', 'A private key needs at least one usage');
};

const makePair = (algorithm, extractable, usages, pkcs8) => {
  const [pub, priv] = USAGES[algorithm.name];
  return {
    publicKey: makeKey('public', true, algorithm, usages.filter(u => pub.includes(u)), keys.publicOf(pkcs8)),
    privateKey: makeKey('private', extractable, algorithm, usages.filter(u => priv.includes(u)), pkcs8),
  };
};

const checkGenerate = (algorithm, usages) => {
  const [pub, priv] = USAGES[algorithm.name];
  checkUsages(usages, [...pub, ...priv]);
  if (!usages.some(u => priv.includes(u))) throw dom('SyntaxError', 'A private key needs at least one usage');
};

const exportDer = (format, key) => {
  if (key.type !== (format === 'spki' ? 'public' : 'private')) {
    throw dom('InvalidAccessError', 'Format ' + format + ' cannot be used for a ' + key.type + ' key');
  }
  return dataOf(key).slice().buffer;
};

const rsa = {
  generateKey: (algorithm, extractable, usages) => {
    checkGenerate(algorithm, usages);
    return makePair(algorithm, extractable, usages, keys.rsaGenerate(algorithm.modulusLength, algorithm.publicExponent));
  },
  importKey: (format, input, algorithm, extractable, usages) => {
    if (format === 'raw') throw dom('NotSupportedError', 'RSA has no raw format');
    const priv = isPrivate(format, input);
    checkImport(algorithm, priv, usages);
    let der = input;
    if (format === 'jwk') {
      if (input.kty !== 'RSA') throw dom('DataError', 'The JWK kty must be "RSA"');
      checkJwk(input, algorithm.name === 'RSA-OAEP' ? 'enc' : 'sig', rsaJwkName(algorithm), extractable, usages);
      der = keys.rsaBuild(['n', 'e', ...(priv ? RSA_PRIVATE : [])].map(k => fromBase64(input[k], k)));
    }
    const [n, publicExponent] = keys.rsaParts(der, priv);
    // Count from the highest non-zero bit, because RSA allows lengths that are not a multiple of 8.
    const modulusLength = n.length * 8 - Math.clz32(n[0]) + 24;
    const full = { name: algorithm.name, modulusLength, publicExponent, hash: algorithm.hash };
    return makeKey(priv ? 'private' : 'public', extractable, full, usages, der);
  },
  exportKey: (format, key) => {
    if (format === 'raw') throw dom('NotSupportedError', 'RSA has no raw format');
    if (format !== 'jwk') return exportDer(format, key);
    const priv = key.type === 'private';
    const parts = keys.rsaParts(dataOf(key), priv).map(toBase64);
    const jwk = { key_ops: [...key.usages], ext: key.extractable, alg: rsaJwkName(key.algorithm), kty: 'RSA' };
    ['n', 'e', ...(priv ? RSA_PRIVATE : [])].forEach((name, i) => { jwk[name] = parts[i]; });
    return jwk;
  },
};

const checkCurve = ({ namedCurve }) => {
  if (!CURVES.includes(namedCurve)) throw dom('NotSupportedError', 'Curve "' + namedCurve + '" is not supported');
};

const ec = {
  generateKey: (algorithm, extractable, usages) => {
    checkCurve(algorithm);
    checkGenerate(algorithm, usages);
    return makePair(algorithm, extractable, usages, keys.ecGenerate(algorithm.namedCurve));
  },
  importKey: (format, input, algorithm, extractable, usages) => {
    checkCurve(algorithm);
    const curve = algorithm.namedCurve, priv = isPrivate(format, input);
    checkImport(algorithm, priv, usages);
    let der = input;
    if (format === 'raw') {
      der = keys.ecFromPoint(curve, input);
    } else if (format === 'jwk') {
      if (input.kty !== 'EC') throw dom('DataError', 'The JWK kty must be "EC"');
      if (input.crv !== curve) throw dom('DataError', 'The JWK uses curve "' + input.crv + '", not "' + curve + '"');
      checkJwk(input, algorithm.name === 'ECDH' ? 'enc' : 'sig', null, extractable, usages);
      der = keys.ecBuild(curve, ['x', 'y', ...(priv ? ['d'] : [])].map(k => fromBase64(input[k], k)));
    }
    keys.ecParts(curve, der, priv);
    return makeKey(priv ? 'private' : 'public', extractable, { name: algorithm.name, namedCurve: curve }, usages, der);
  },
  exportKey: (format, key) => {
    const priv = key.type === 'private';
    if (format === 'raw' && priv) throw dom('InvalidAccessError', 'The raw format cannot be used for a private key');
    if (format === 'pkcs8' || format === 'spki') return exportDer(format, key);
    const crv = key.algorithm.namedCurve;
    const [x, y, d] = keys.ecParts(crv, dataOf(key), priv);
    if (format === 'raw') return new Uint8Array([4, ...x, ...y]).buffer;
    const jwk = { key_ops: [...key.usages], ext: key.extractable, kty: 'EC', x: toBase64(x), y: toBase64(y), crv };
    if (priv) jwk.d = toBase64(d);
    return jwk;
  },
};

module.exports = { rsa, ec };
