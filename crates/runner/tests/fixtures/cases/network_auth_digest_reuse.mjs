// Digest: server hỏi bằng 401, client ký rồi gửi lại, ngay trong một request của lần chạy.
import { script } from '../helpers.mjs';

const digest = (values) => ({
  type: 'digest',
  digest: Object.entries({ username: 'u', password: 'mật khẩu', clientNonce: 'cn', ...values }).map(([key, value]) => ({ key, value })),
});
const moved = (path) => ({ status: 302, headers: [['Location', path]] });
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
  {
    name: 'digest: request đã ký được nhận rồi trang đích của redirect mới trả 401 thì giữ nguyên 401, không gửi lại',
    replies: {
      '/a': [ask('nonce="n1", qop="auth"'), done],
      '/b': moved('/b2'),
      '/b2': [ask('nonce="n2", qop="auth"'), done],
    },
    collection: { event: [show], auth: digest(), item: [get('A', '/a'), get('B', '/b', undefined, { method: 'POST', body: { mode: 'raw', raw: 'x' } })] },
  },
  {
    name: 'digest đặt sẵn nonce: trang đích của redirect trả 401 thì cũng không gửi lại',
    replies: { '/a': moved('/a2'), '/a2': [ask('nonce="n2", qop="auth"'), done] },
    collection: { event: [show], item: [get('A', '/a', digest({ realm: 'r', nonce: 'n0', qop: 'auth', nonceCount: '00000001', algorithm: 'MD5' }))] },
  },
  {
    name: 'digest: POST chưa ký được nhận rồi trang đích của redirect mới đòi đăng nhập',
    why: 'Postman đăng nhập rồi gửi lại cả POST đã được nhận, nên dữ liệu bị tạo hai lần',
    ours: ({ requests, console }) => {
      requests.splice(2);
      console[0].splice(2, 2, 401, 'chưa đăng nhập');
    },
    replies: { '/a': moved('/a2'), '/a2': [ask('nonce="n1", qop="auth"'), done] },
    collection: { event: [show], item: [get('A', '/a', digest(), { method: 'POST', body: { mode: 'raw', raw: 'x' } })] },
  },
  {
    name: 'digest: POST bị chuyển bằng 307 thì chưa ai nhận, nên đăng nhập rồi gửi lại',
    replies: { '/a': { ...moved('/a2'), status: 307 }, '/a2': [ask('nonce="n1", qop="auth"'), done] },
    collection: { event: [show], item: [get('A', '/a', digest(), { method: 'POST', body: { mode: 'raw', raw: 'x' } })] },
  },
];
