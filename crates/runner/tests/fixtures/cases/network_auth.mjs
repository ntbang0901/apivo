// Kiểu xác thực gửi được ngay, không phải chờ server hỏi: kế thừa, biến, đi cùng header gõ tay, script sửa.
import { script } from '../helpers.mjs';

const auth = (type, values) => ({ type, [type]: Object.entries(values).map(([key, value]) => ({ key, value })) });
const basic = (username, password) => auth('basic', { username, password });
const bearer = (token) => auth('bearer', { token });
const none = { type: 'noauth' };
const before = (...lines) => script('prerequest', ...lines);
const after = (...lines) => script('test', ...lines);
const get = (name, own, ...event) => ({ name, event, request: { method: 'GET', url: '__BASE__/a?q=1', ...own } });
const folder = (name, own, ...item) => ({ name, auth: own, item });
const header = (...pairs) => pairs.map(([key, value, disabled]) => ({ key, value, disabled }));
const show = after("console.log(pm.info.requestName, pm.request.auth ? pm.request.auth.type : pm.request.auth, pm.request.headers.get('Authorization'));");

export default [
  {
    name: 'request thắng folder, folder thắng collection, noauth chặn lại, null thì lấy của cấp trên',
    collection: {
      event: [show],
      auth: bearer('collection'),
      item: [
        get('A'),
        get('B', { auth: basic('u', 'p') }),
        get('C', { auth: none }),
        get('D', { auth: null }),
        folder('F1', undefined, get('E')),
        folder(
          'F2',
          basic('f', '2'),
          get('G'),
          folder('F3', undefined, get('H')),
          folder('F4', none, get('I'), get('J', { auth: bearer('j') })),
          folder('F5', null, get('K')),
        ),
      ],
    },
  },
  {
    name: 'không có xác thực ở cấp nào',
    collection: { event: [show], item: [get('A'), get('B', { auth: none }), get('C', { auth: { type: null } }), get('D', { auth: {} })] },
  },
  {
    name: 'biến trong tham số: lồng nhau, đặt ngay trước khi gửi, rỗng, chưa khai báo',
    environment: { t: 'một', user: 'tên {{t}}', empty: '' },
    collection: {
      event: [before("pm.variables.set('late', 'muon'); pm.environment.set('t', 'hai');"), show],
      auth: bearer('{{t}}-{{late}}'),
      item: [
        get('A'),
        get('B', { auth: basic('{{user}}', '{{khong_co}}') }),
        get('C', { auth: bearer('{{empty}}') }),
        get('D', { auth: bearer('{{khong_co}}') }),
      ],
    },
  },
  {
    name: 'basic: ô trống, ô thiếu, dấu hai chấm, tiếng Việt, số, dạng object kiểu cũ, ô lặp lại',
    collection: {
      event: [show],
      item: [
        get('A', { auth: basic('', '') }),
        get('B', { auth: basic('chỉ tên') }),
        get('C', { auth: basic(undefined, 'chỉ mật khẩu') }),
        get('D', { auth: basic('a:b', 'c:d') }),
        get('E', { auth: basic('đường', 'mật khẩu') }),
        get('F', { auth: basic(null, null) }),
        get('G', { auth: basic(123, true) }),
        get('H', { auth: { type: 'basic', basic: { username: 'kiểu', password: 'cũ' } } }),
        get('I', { auth: { type: 'basic', basic: [...basic('x').basic, ...basic('y', 'z').basic] } }),
        get('K', { auth: { type: 'basic' } }),
      ],
    },
  },
  {
    name: 'bearer: rỗng, có dấu cách, số, dạng object kiểu cũ, đã có sẵn chữ Bearer',
    collection: {
      event: [show],
      item: [
        get('A', { auth: bearer('') }),
        get('B', { auth: bearer(' co cach ') }),
        get('C', { auth: bearer(5) }),
        get('D', { auth: { type: 'bearer', bearer: { token: 'cu' } } }),
        get('E', { auth: bearer('Bearer x') }),
      ],
    },
  },
  {
    name: 'ô xác thực không có giá trị',
    why: 'Postman đổi giá trị thiếu thành chữ "undefined" hay "null" rồi gửi đi. s1post coi đó là ô trống và báo khi thiếu token',
    ours: ({ requests, console }) => {
      for (const [at, value] of [undefined, undefined, 'Basic dTo=', 'Basic dTo='].entries()) {
        requests[at].headers = requests[at].headers.flatMap((header) => (header[0] !== 'Authorization' ? [header] : value ? [['Authorization', value]] : []));
        console[at][3] = value ?? 'undefined';
      }
    },
    collection: {
      event: [show],
      item: [
        get('A', { auth: { type: 'bearer', bearer: [{ key: 'token', type: 'string' }] } }),
        get('B', { auth: { type: 'bearer', bearer: [{ key: 'token', value: null, type: 'string' }] } }),
        get('C', {
          auth: {
            type: 'basic',
            basic: [
              { key: 'username', value: 'u', type: 'string' },
              { key: 'password', type: 'string' },
            ],
          },
        }),
        get('D', {
          auth: {
            type: 'basic',
            basic: [
              { key: 'username', value: 'u', type: 'string' },
              { key: 'password', value: null, type: 'string' },
            ],
          },
        }),
      ],
    },
  },
  {
    name: 'apikey trong header: đè header gõ tay cùng tên, tên hoặc giá trị rỗng',
    collection: {
      item: [
        get('A', { auth: auth('apikey', { key: 'X-Key', value: 'v', in: 'header' }) }),
        get('B', { auth: auth('apikey', { key: 'X-Key', value: 'v' }) }),
        get('C', { auth: auth('apikey', { key: 'x-key', value: 'moi' }), header: header(['X-Key', 'cu'], ['X-1', '1']) }),
        get('D', { auth: auth('apikey', { key: '', value: 'v' }) }),
        get('E', { auth: auth('apikey', { key: 'X-Key', value: '' }) }),
        get('F', {
          method: 'POST',
          auth: auth('apikey', { key: 'Content-Type', value: 'text/x' }),
          body: { mode: 'raw', raw: '{}', options: { raw: { language: 'json' } } },
        }),
      ],
    },
  },
  {
    name: 'apikey trong query: thêm vào cuối, đè tham số cùng tên, URL chưa có query hoặc có #',
    collection: {
      item: [
        get('A', { auth: auth('apikey', { key: 'k', value: 'v w&=đ', in: 'query' }) }),
        get('B', { url: '__BASE__/a?k=cu&z=1', auth: auth('apikey', { key: 'k', value: 'moi', in: 'query' }) }),
        get('C', { auth: auth('apikey', { key: '', value: 'v', in: 'query' }) }),
        get('D', { auth: auth('apikey', { key: 'k', value: '', in: 'query' }) }),
        get('E', { url: '__BASE__', auth: auth('apikey', { key: 'k', value: 'v', in: 'query' }) }),
        get('F', { url: '__BASE__/x#y', auth: auth('apikey', { key: 'k', value: 'v', in: 'query' }) }),
      ],
    },
  },
  {
    name: 'oauth2: tiền tố tự đặt, đưa token vào query, token rỗng hoặc thiếu',
    collection: {
      item: [
        get('A', { auth: auth('oauth2', { accessToken: 'tok' }) }),
        get('B', { auth: auth('oauth2', { accessToken: 'tok', addTokenTo: 'header', headerPrefix: 'Token' }) }),
        get('C', { auth: auth('oauth2', { accessToken: 'tok', headerPrefix: '' }) }),
        get('D', { auth: auth('oauth2', { accessToken: 'tok', headerPrefix: 'JWT ', tokenType: 'bearer' }) }),
        get('E', { auth: auth('oauth2', { accessToken: 'tok', tokenType: 'MAC' }) }),
        get('F', { auth: auth('oauth2', { accessToken: 't k+/=', addTokenTo: 'queryParams' }) }),
        get('G', { url: '__BASE__/a?access_token=cu&z=1', auth: auth('oauth2', { accessToken: 'tok', addTokenTo: 'queryParams' }) }),
        get('H', { auth: auth('oauth2', { accessToken: '' }) }),
        get('I', { auth: auth('oauth2', {}) }),
      ],
    },
  },
  {
    name: 'Authorization gõ tay đi cùng xác thực',
    collection: {
      event: [show],
      item: [
        get('A', { auth: bearer('auth'), header: header(['Authorization', 'tay'], ['X-1', '1']) }),
        get('B', { auth: basic('u', 'p'), header: header(['authorization', 'tay'], ['X-1', '1']) }),
        get('C', { auth: bearer(''), header: header(['authorization', 'tay'], ['X-1', '1']) }),
        get('D', { auth: bearer('auth'), header: header(['authorization', 'tay', true], ['X-1', '1']) }),
        get('E', { auth: none, header: header(['authorization', 'tay']) }),
        get('F', { auth: auth('oauth2', { accessToken: 'auth' }), header: header(['authorization', 'tay']) }),
        get('G', { auth: auth('oauth2', { accessToken: 'auth', addTokenTo: 'queryParams' }), header: header(['authorization', 'tay']) }),
        get('H', { auth: auth('apikey', { key: 'Authorization', value: 'auth' }), header: header(['authorization', 'tay']) }),
      ],
    },
  },
  {
    name: 'script trước khi gửi đổi xác thực',
    collection: {
      event: [show],
      auth: bearer('cha'),
      item: [
        get('A', { auth: basic('u', 'p') }, before("pm.request.auth.update([{ key: 'password', value: 'moi' }]);")),
        get('B', { auth: basic('u', 'p') }, before("pm.request.auth.parameters().upsert({ key: 'password', value: 'moi' });")),
        get('C', { auth: basic('u', 'p') }, before("pm.request.auth.use('bearer', [{ key: 'token', value: 'script' }]);")),
        get('D', {}, before("pm.request.authorizeUsing('basic', { username: 'a', password: 'b' });")),
        get('E', { auth: basic('u', 'p') }, before('pm.request.authorizeUsing(null);')),
        get('F', { auth: basic('u', 'p') }, before("pm.request.authorizeUsing('noauth');")),
        get('G', { auth: basic('u', 'p') }, before('pm.request.auth = null;')),
        get('H', { auth: basic('u', 'p') }, before("pm.request.auth = { type: 'bearer', bearer: [{ key: 'token', value: 'script' }] };")),
        get('I', { auth: basic('u', 'p') }, before("pm.request.auth.clear('basic');")),
        get('K', {}, before("pm.request.headers.add({ key: 'Authorization', value: 'script' });")),
        get('L', { auth: none }, before("pm.request.headers.upsert({ key: 'Authorization', value: 'script' });")),
      ],
    },
  },
];
