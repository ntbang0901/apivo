// Digest: the server challenges with 401 and the client signs and resends, within one request of the run.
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
    name: 'digest on the collection: later requests and iterations sign at once with the known nonce',
    replies: { '/a': [ask('nonce="n1", qop="auth"'), done] },
    iterations: 2,
    collection: { event: [show], auth: digest(), item: [get('A', '/a'), get('B', '/a')] },
  },
  {
    name: 'digest: a signed request is accepted and the redirect target answers 401, which is kept without resending',
    replies: {
      '/a': [ask('nonce="n1", qop="auth"'), done],
      '/b': moved('/b2'),
      '/b2': [ask('nonce="n2", qop="auth"'), done],
    },
    collection: { event: [show], auth: digest(), item: [get('A', '/a'), get('B', '/b', undefined, { method: 'POST', body: { mode: 'raw', raw: 'x' } })] },
  },
  {
    name: 'digest with a preset nonce: a 401 from the redirect target is not resent either',
    replies: { '/a': moved('/a2'), '/a2': [ask('nonce="n2", qop="auth"'), done] },
    collection: { event: [show], item: [get('A', '/a', digest({ realm: 'r', nonce: 'n0', qop: 'auth', nonceCount: '00000001', algorithm: 'MD5' }))] },
  },
  {
    name: 'digest: an unsigned POST is accepted and only the redirect target asks to sign in',
    why: 'Postman signs in and resends the accepted POST, creating the data twice',
    ours: ({ requests, console }) => {
      requests.splice(2);
      console[0].splice(2, 2, 401, 'chưa đăng nhập');
    },
    replies: { '/a': moved('/a2'), '/a2': [ask('nonce="n1", qop="auth"'), done] },
    collection: { event: [show], item: [get('A', '/a', digest(), { method: 'POST', body: { mode: 'raw', raw: 'x' } })] },
  },
  {
    name: 'digest: a POST redirected with 307 was not accepted, so sign in and resend',
    replies: { '/a': { ...moved('/a2'), status: 307 }, '/a2': [ask('nonce="n1", qop="auth"'), done] },
    collection: { event: [show], item: [get('A', '/a', digest(), { method: 'POST', body: { mode: 'raw', raw: 'x' } })] },
  },
];
