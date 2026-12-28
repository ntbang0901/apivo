// Keys live only for one data generation. In the result files a key is replaced by a label such as
// {{rsa-pkcs8}}, and the test replaces that label with a key it makes itself. So the repository holds no private key.
import { constants, generateKeyPairSync, publicDecrypt } from 'node:crypto';

const pkcs8 = { type: 'pkcs8', format: 'pem' };
const { privateKey: rsa, publicKey: rsaPublic } = generateKeyPairSync('rsa', { modulusLength: 2048 });
const ec = namedCurve => generateKeyPairSync('ec', { namedCurve }).privateKey.export(pkcs8);
const keys = {
  'rsa-pkcs8': rsa.export(pkcs8),
  'rsa-pkcs1': rsa.export({ type: 'pkcs1', format: 'pem' }),
  ec256: ec('prime256v1'),
  ec384: ec('secp384r1'),
  ec521: ec('secp521r1'),
};

export const key = name => keys[name];
export const oneLine = name => keys[name].replace(/\n/g, '');
export const base64 = name => keys[name].replace(/-----[^-]+-----|\s/g, '');

const labels = Object.keys(keys).flatMap(name => [
  [key(name), '{{' + name + '}}'],
  [oneLine(name), '{{' + name + ':line}}'],
  [base64(name), '{{' + name + ':base64}}'],
]);

/** Auth parameters with every key replaced by its label. */
export const hideKeys = params => Object.fromEntries(Object.entries(params).map(([name, value]) =>
  [name, typeof value === 'string' ? labels.reduce((text, [secret, label]) => text.replace(secret, label), value) : value]));

/** An RSA signature opened with the public key: the hash of the signed string, independent of the key. */
export const openRsa = signature =>
  publicDecrypt({ key: rsaPublic, padding: constants.RSA_PKCS1_PADDING }, Buffer.from(signature, 'base64')).toString('hex');
