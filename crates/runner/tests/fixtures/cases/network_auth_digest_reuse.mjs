// Digest: server hỏi bằng 401, client ký rồi gửi lại, ngay trong một request của lần chạy.
import { script } from '../helpers.mjs';

const digest = (values) => ({
  type: 'digest',
  digest: Object.entries({ username: 'u', password: 'mật khẩu', clientNonce: 'cn', ...values }).map(([key, value]) => ({ key, value })),
});
const get = (name, path, auth, more) => ({ name, request: { method: 'GET', url: `__BASE__${path}`, auth, ...more } });
const show = script('test', 'console.log(pm.info.requestName, pm.response.code, pm.response.text());');

const ask = (rest, status = 401) => ({ status, headers: [['WWW-Authenticate', `Digest realm="r", ${rest}`]], body: 'chưa đăng nhập' });
const done = { body: 'xong' };

export default [
  {
    name: 'digest đặt ở collection: request sau và vòng sau ký luôn bằng nonce đã biết',
    replies: { '/a': [ask('nonce="n1", qop="auth"'), done] },
    iterations: 2,
    collection: { event: [show], auth: digest(), item: [get('A', '/a'), get('B', '/a')] },
  },
];
