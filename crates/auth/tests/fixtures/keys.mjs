// Khóa chỉ sống trong một lần sinh dữ liệu. Trong file kết quả, chỗ của khóa là một nhãn như
// {{rsa-pkcs8}}, và test thay nhãn đó bằng khóa nó tự tạo. Nhờ vậy repo không có khóa riêng nào.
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

/** Tham số xác thực với mọi khóa đã thay bằng nhãn. */
export const hideKeys = params => Object.fromEntries(Object.entries(params).map(([name, value]) =>
  [name, typeof value === 'string' ? labels.reduce((text, [secret, label]) => text.replace(secret, label), value) : value]));

/** Chữ ký RSA mở bằng khóa công khai: chính là mã băm của chuỗi được ký, không phụ thuộc khóa nào. */
export const openRsa = signature =>
  publicDecrypt({ key: rsaPublic, padding: constants.RSA_PKCS1_PADDING }, Buffer.from(signature, 'base64')).toString('hex');
