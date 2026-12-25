// Digest: server hỏi bằng 401, client ký rồi gửi lại, ngay trong một request của lần chạy.
import { createHash } from 'node:crypto';
import { script } from '../helpers.mjs';

const digest = (values) => ({
  type: 'digest',
  digest: Object.entries({ username: 'u', password: 'mật khẩu', clientNonce: 'cn', ...values }).map(([key, value]) => ({ key, value })),
});
const get = (name, path, auth, more) => ({ name, request: { method: 'GET', url: `__BASE__${path}`, auth, ...more } });
const show = script('test', 'console.log(pm.info.requestName, pm.response.code, pm.response.text());');
const json = { mode: 'raw', raw: '{"a":"ộ"}', options: { raw: { language: 'json' } } };
const form = { mode: 'urlencoded', urlencoded: [{ key: 'x', value: 'y z' }] };

const ask = (rest, status = 401) => ({ status, headers: [['WWW-Authenticate', `Digest realm="r", ${rest}`]], body: 'chưa đăng nhập' });
const done = { body: 'xong' };
const moved = (path) => ({ status: 302, headers: [['Location', path]] });

const setHeader = (request, value) => {
  request.headers.find(([name]) => name === 'Authorization')[1] = value;
};
function answer({ path, nonce = 'n1', algorithm = 'MD5' }) {
  const hash = (text) => createHash(algorithm.replace('-', '')).update(text).digest('hex');
  const response = hash([hash('u:r:mật khẩu'), nonce, '00000001', 'cn', 'auth', hash(`GET:${path}`)].join(':'));
  return `Digest username="u", realm="r", nonce="${nonce}", uri="${path}", algorithm="${algorithm}", qop=auth, nc=00000001, cnonce="cn", response="${response}"`;
}

export default [
  {
    name: 'digest: bị hỏi thì ký rồi gửi lại cả query lẫn body',
    replies: {
      '/a': [ask('nonce="n1", qop="auth", opaque="o", algorithm=MD5'), done],
      '/b': [ask('nonce="n1"'), done],
      '/c': [ask('nonce="n1", qop="auth-int"'), done],
    },
    collection: {
      event: [show],
      item: [
        get('A', '/a?x=1&y=ổi', digest()),
        get('B', '/b', digest(), { method: 'POST', body: json }),
        get('C', '/c', digest(), { method: 'PUT', body: form }),
      ],
    },
  },
  {
    name: 'digest: chọn sẵn SHA-256, mật khẩu trống, có header Authorization gõ tay',
    replies: { '/a': [ask('nonce="n1", qop="auth", algorithm=SHA-256'), done], '/b': [ask('nonce="n1"'), done], '/c': [ask('nonce="n1"'), done] },
    collection: {
      event: [show],
      item: [
        get('A', '/a', digest({ algorithm: 'SHA-256' })),
        get('B', '/b', digest({ password: '' })),
        get('C', '/c', digest(), { header: [{ key: 'Authorization', value: 'tay' }] }),
      ],
    },
  },
  {
    name: 'digest: không hỏi, không hỏi Digest, hỏi bằng 403, hoặc đã tắt gửi lại',
    replies: {
      '/a': done,
      '/b': { status: 401, headers: [['WWW-Authenticate', 'Basic realm="r"']] },
      '/c': { status: 401 },
      '/d': ask('nonce="n1"', 403),
      '/e': ask('nonce="n1"'),
    },
    collection: {
      event: [show],
      item: [
        get('A', '/a', digest()),
        get('B', '/b', digest()),
        get('C', '/c', digest()),
        get('D', '/d', digest()),
        get('E', '/e', digest({ disableRetryRequest: true })),
      ],
    },
  },
  {
    name: 'digest: sai mật khẩu thì dừng sau một lần trả lời',
    replies: { '/a': ask('nonce="n1", qop="auth"'), '/b': done },
    collection: { event: [show], item: [get('A', '/a', digest()), get('B', '/b')] },
  },
  {
    name: 'digest: redirect trước và sau khi bị hỏi, cookie đặt ngay trên 401',
    replies: {
      '/a': moved('/a2'),
      '/a2': [ask('nonce="n1"'), done],
      '/b': [{ ...ask('nonce="n1"'), headers: [...ask('nonce="n1"').headers, ['Set-Cookie', 'phien=1; Path=/']] }, moved('/b2')],
      '/b2': done,
    },
    collection: { event: [show], item: [get('A', '/a', digest()), get('B', '/b', digest())] },
  },
  {
    name: 'digest đặt ở request: vòng sau hỏi lại từ đầu',
    replies: { '/a': [ask('nonce="n1", qop="auth"'), done, ask('nonce="n2", qop="auth"'), done] },
    iterations: 2,
    collection: { event: [show], item: [get('A', '/a', digest())] },
  },
  {
    name: 'digest: nonce hết hạn thì ký lại',
    why: 'stale=true nghĩa là mật khẩu đúng, chỉ có nonce cũ (RFC 7616 mục 3.3). Postman dừng ở 401',
    ours: ({ requests, console }) => {
      requests.push(structuredClone(requests[1]));
      setHeader(requests[2], answer({ path: '/a', nonce: 'n2' }));
      console[0].splice(2, 2, 200, 'xong');
    },
    replies: { '/a': [ask('nonce="n1", qop="auth"'), ask('nonce="n2", qop="auth", stale=true'), done] },
    collection: { event: [show], item: [get('A', '/a', digest())] },
  },
  {
    name: 'digest: theo thuật toán, qop và danh sách lựa chọn của server',
    why: 'Postman bỏ qua thuật toán server đòi, bỏ qua qop không có nháy hoặc có hai giá trị, và không đọc được Digest đứng sau Basic trên cùng một dòng',
    ours: ({ requests, console }) => {
      setHeader(requests[1], answer({ path: '/a', algorithm: 'SHA-256' }));
      setHeader(requests[3], answer({ path: '/b' }));
      setHeader(requests[5], answer({ path: '/c' }));
      requests.push({ ...structuredClone(requests[1]), line: requests[6].line });
      setHeader(requests[7], answer({ path: '/d' }));
      console[3].splice(2, 2, 200, 'xong');
    },
    replies: {
      '/a': [ask('nonce="n1", qop="auth", algorithm=SHA-256'), done],
      '/b': [ask('nonce="n1", qop=auth'), done],
      '/c': [ask('nonce="n1", qop="auth,auth-int"'), done],
      '/d': [{ status: 401, headers: [['WWW-Authenticate', 'Basic realm="x", Digest realm="r", nonce="n1", qop="auth"']] }, done],
    },
    collection: { event: [show], item: ['/a', '/b', '/c', '/d'].map((path) => get(path, path, digest())) },
  },
];
