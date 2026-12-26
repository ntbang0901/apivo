// Redirect trong cùng host và sang host khác: header, cookie, xác thực nào còn đi theo.
import { script } from '../helpers.mjs';

// Server chỉ nghe ở 127.0.0.1, nhưng "localhost" cũng tới đó và được tính là host khác.
const before = script(
  'prerequest',
  "pm.variables.set('local', '__BASE__'.replace('127.0.0.1', 'localhost'));",
  "pm.variables.set('login', '__BASE__'.replace('//', '//u:p%40@'));",
);
const to = (status, path) => ({ status, headers: [['Location', path]] });
const arrived = { body: 'đến nơi' };

const auth = (type, values) => ({ type, [type]: Object.entries(values).map(([key, value]) => ({ key, value })) });
const basic = auth('basic', { username: 'u', password: 'p' });
const headers = (values) => Object.entries(values).map(([key, value]) => ({ key, value }));
const typed = headers({ 'X-Toi': '1', Accept: 'application/json', Authorization: 'tay', Cookie: 'go=tay', 'If-None-Match': '"1"', Origin: 'http://goc' });
const text = { mode: 'raw', raw: 'xin chào' };
const keep = { followAuthorizationHeader: true };

/** /cung đi tiếp trong cùng host; /khac gửi từ localhost rồi sang 127.0.0.1. */
const replies = {
  '/cung': to(302, '/dich'),
  '/khac': to(302, '__BASE__/dich'),
  '/cung307': to(307, '/dich'),
  '/khac307': to(307, '__BASE__/dich'),
  '/dich': arrived,
};
const only = (...paths) => Object.fromEntries([...paths, '/dich'].map((path) => [path, replies[path]]));
const same = (own, path = '/cung') => ({ name: `${path} cùng host`, request: { method: 'GET', url: `__BASE__${path}`, ...own } });
const other = (own, path = '/khac') => ({ name: `${path} khác host`, request: { method: 'GET', url: `{{local}}${path}`, ...own } });
const run = (more, ...item) => ({ collection: { event: [before], ...more, item } });

export default [
  {
    name: 'header gõ tay, cùng host thì giữ hết',
    replies: only('/cung', '/cung307'),
    ...run({}, same({ header: typed }), same({ method: 'POST', header: typed, body: text }, '/cung307')),
  },
  {
    name: 'header gõ tay, khác host thì bỏ Authorization và Cookie',
    newman: 'Newman 6.2.3 vẫn gửi Cookie gõ tay sang host khác',
    replies: only('/khac', '/khac307'),
    ...run({}, other({ header: typed }), other({ method: 'POST', header: typed, body: text }, '/khac307')),
  },
  {
    name: 'followAuthorizationHeader giữ Authorization khi sang host khác',
    replies: only('/khac'),
    ...run({ protocolProfileBehavior: keep }, other({ header: headers({ Authorization: 'tay' }) }), other({ auth: basic })),
  },
  { name: 'auth basic và bearer', replies: only('/cung', '/khac'), ...run({ auth: basic }, same(), other(), other({ auth: auth('bearer', { token: 'tk' }) })) },
  {
    name: 'auth apikey: header vẫn sang host khác, query thì không lặp lại',
    replies: only('/cung', '/khac'),
    ...run(
      {},
      other({ auth: auth('apikey', { key: 'X-Key', value: 'k' }) }),
      same({ url: '__BASE__/cung?a=1', auth: auth('apikey', { key: 'k', value: 'v', in: 'query' }) }),
    ),
  },
  {
    name: 'digest: sang host khác rồi mới bị hỏi thì vẫn trả lời, đã ký rồi mới sang thì không gửi theo',
    replies: {
      '/a': to(302, '__BASE__/hoi'),
      '/hoi': [{ status: 401, headers: [['WWW-Authenticate', 'Digest realm="r", nonce="n1"']] }, arrived],
      '/b': [{ status: 401, headers: [['WWW-Authenticate', 'Digest realm="r", nonce="n1"']] }, to(302, '__BASE__/dich')],
      '/dich': arrived,
    },
    ...run({}, ...['/a', '/b'].map((path) => other({ auth: auth('digest', { username: 'u', password: 'p' }) }, path))),
  },
  {
    name: 'sang host khác rồi quay lại thì Authorization đã mất hẳn',
    replies: { '/khac': to(302, '__BASE__/ve'), '/ve': to(302, '/dich'), '/dich': arrived },
    ...run({}, other({ header: headers({ Authorization: 'tay', 'X-Toi': '1' }) })),
  },
  {
    name: 'Host gõ tay',
    replies: only('/cung', '/khac'),
    ...run({}, same({ header: headers({ Host: 'gia.vn', 'X-Toi': '1' }) }), other({ header: headers({ Host: 'gia.vn' }) })),
  },
  {
    name: 'tên và mật khẩu trong URL thành Authorization, đi theo như auth basic',
    why: 'RFC 9110 mục 10.1.3 cấm Referer mang tên và mật khẩu. Postman gửi cả hai',
    ours: ({ requests }) => {
      for (const { headers: sent } of requests) {
        const referer = sent.find(([name]) => name === 'Referer');
        if (referer) referer[1] = referer[1].replace('u:p%40@', '');
      }
    },
    replies: only('/cung', '/khac'),
    ...run({}, same({ url: '{{login}}/cung' }), {
      name: 'khác host',
      request: { method: 'GET', url: '{{login}}/khac' },
      event: [script('prerequest', "pm.variables.set('login', pm.variables.get('login').replace('127.0.0.1', 'localhost'));")],
    }),
  },
];
