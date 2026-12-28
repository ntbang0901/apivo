// Pre-request scripts assign empty values, delete properties, and add a header differing only in case.
import { script } from '../helpers.mjs';

const header = [{ key: 'X-One', value: '1' }, { key: 'X-Two', value: '2' }];
const raw = { mode: 'raw', raw: 'có' };
const edit = (code, own = {}) => ({
  name: code,
  event: [script('prerequest', code)],
  request: { method: 'POST', url: '__BASE__/a', header, body: raw, ...own },
});
const list = (name, ...item) => ({ name, collection: { item } });

export default [
  {
    ...list('without a url nothing is sent', ...["= ''", '= null'].map((value) => edit(`pm.request.url ${value};`)), edit('delete pm.request.url;')),
    why: 'Postman has no error code for an empty URL; s1post says why it was not sent',
    ours: ({ networkErrors }) => {
      for (const error of networkErrors) error.code = 'the URL is empty';
    },
  },
  list('without a method GET is sent', edit('pm.request.method = null;'), edit('delete pm.request.method;')),
  list('removing headers removes every typed header', edit('pm.request.headers = null;'), edit('delete pm.request.headers;'), edit('pm.request.headers.clear();'), edit('pm.request.header = [];')),
  list(
    'body: null and empty string remove it, undefined and delete keep it',
    edit('pm.request.body = null;'),
    edit("pm.request.body = '';"),
    edit('pm.request.body = undefined;'),
    edit('delete pm.request.body;'),
  ),
  list(
    'assigning an empty auth keeps the old one',
    ...['null', 'undefined', "''"].map((value) =>
      edit(`pm.request.auth = ${value};`, { auth: { type: 'basic', basic: [{ key: 'username', value: 'u' }, { key: 'password', value: 'p' }] } }),
    ),
  ),
  list(
    'a script header replaces a same-named one of another case, in its old position',
    edit("pm.request.headers.add({ key: 'x-one', value: 'moi' });"),
    edit("pm.request.headers.add({ key: 'x-one', value: 'moi', disabled: true });"),
    edit("pm.request.headers.prepend({ key: 'x-two', value: 'moi' });"),
    edit("pm.request.headers.add({ key: 'x-one', value: 'a' }); pm.request.headers.add({ key: 'X-ONE', value: 'b' });"),
    edit("pm.request.headers.upsert({ key: 'x-one', value: 'moi' });"),
  ),
  list(
    'insert a header at a missing position and merge lists',
    edit("pm.request.headers.insertAfter({ key: 'X-Dau', value: '0' }, 'khong-co');"),
    edit("pm.request.headers.insert({ key: 'X-Cuoi', value: '0' }, 'khong-co');"),
    edit("pm.request.headers.assimilate([{ key: 'X-Moi', value: '3' }, { key: 'X-One', value: '4' }]);"),
    edit("pm.request.headers.assimilate({ 'X-Moi': '3' });"),
  ),
];
