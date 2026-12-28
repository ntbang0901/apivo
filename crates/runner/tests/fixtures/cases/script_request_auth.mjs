// Pre-request scripts edit auth: in place, replaced, removed, and auth inherited from the collection.
import { script } from '../helpers.mjs';

const bearer = (token) => ({ type: 'bearer', bearer: [{ key: 'token', value: token, type: 'string' }] });
const basic = (username, password) => ({ type: 'basic', basic: [{ key: 'username', value: username }, { key: 'password', value: password }] });
const edit = (name, code, auth) => ({
  name,
  event: [script('prerequest', ...[code].flat())],
  request: { method: 'GET', url: '__BASE__/a', ...(auth && { auth }) },
});
const environment = { x: 'gia-tri' };

export default [
  {
    name: 'edit request auth: update, use, assign an object, authorizeUsing',
    environment,
    collection: {
      item: [
        edit('update object', "pm.request.auth.update({ token: 'moi-{{x}}' }, 'bearer');", bearer('cu')),
        edit('update mảng', "pm.request.auth.update([{ key: 'token', value: 'moi-{{x}}' }]);", bearer('cu')),
        edit('use', "pm.request.auth.use('basic', { username: 'u', password: 'p' });", bearer('cu')),
        edit('gán object', "pm.request.auth = { type: 'bearer', bearer: [{ key: 'token', value: 't-{{x}}' }] };", basic('a', 'b')),
        edit('chưa có auth', "pm.request.auth = { type: 'bearer', bearer: [{ key: 'token', value: 't-{{x}}' }] };"),
        edit('authorizeUsing', "pm.request.authorizeUsing('bearer', [{ key: 'token', value: 'au' }]);"),
        edit('apikey', "pm.request.auth.update({ value: 'moi' });", {
          type: 'apikey',
          apikey: [{ key: 'key', value: 'X-Key' }, { key: 'value', value: 'cu' }, { key: 'in', value: 'query' }],
        }),
      ],
    },
  },
  {
    name: 'noauth removes auth, while assigning null or undefined keeps the old auth',
    collection: {
      item: [
        edit('noauth', "pm.request.auth.use('noauth');", bearer('cu')),
        edit('gán noauth', "pm.request.auth = { type: 'noauth' };", bearer('cu')),
        edit('undefined', 'pm.request.auth = undefined;', bearer('cu')),
        edit('null', 'pm.request.auth = null;', bearer('cu')),
      ],
    },
  },
  {
    name: 'inherited collection auth: pre-request scripts do not see it yet, can override it, post-response scripts see it',
    environment,
    collection: {
      auth: bearer('chung-{{x}}'),
      event: [script('test', 'console.log(pm.info.requestName, pm.request.auth?.type, pm.request.headers.get("Authorization"));')],
      item: [
        edit('kế thừa', 'console.log(pm.request.auth?.type, pm.request.headers.has("Authorization"));'),
        edit('ghi đè', "pm.request.auth = { type: 'bearer', bearer: [{ key: 'token', value: 'rieng' }] };"),
        edit('authorizeUsing', "pm.request.authorizeUsing('basic', { username: 'u', password: 'p' });"),
        edit('noauth của request', 'console.log(pm.request.auth.type);', { type: 'noauth' }),
      ],
    },
  },
  {
    name: 'a typed Authorization header when the request already has auth',
    environment: { token: 'moi' },
    collection: {
      item: [
        edit('thêm', "pm.request.headers.add({ key: 'Authorization', value: 'tay' });", bearer('cu')),
        edit('không có auth', "pm.request.headers.upsert({ key: 'Authorization', value: 'Bearer ' + pm.environment.get('token') });"),
        edit('có auth basic', "pm.request.headers.upsert({ key: 'authorization', value: 'tay {{token}}' });", basic('u', 'p')),
      ],
    },
  },
];
