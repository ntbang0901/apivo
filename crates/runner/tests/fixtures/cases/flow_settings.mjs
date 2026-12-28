// protocolProfileBehavior on collection, folder, request and run-wide settings: which level wins.
// Most cases use disableBodyPruning since it only adds or removes a body, involving no other request.
const PRUNE = { disableBodyPruning: false };
const KEEP = { disableBodyPruning: true };
const settings = (values) => (values === undefined ? {} : { protocolProfileBehavior: values });
/** A GET with a body: the body is only sent with disableBodyPruning. */
const get = (name, values) => ({ name, request: { method: 'GET', url: `__BASE__/${name}`, body: { mode: 'raw', raw: 'có body' } }, ...settings(values) });
const visit = (name, url, values, method = 'GET') => ({ name, request: { method, url: `__BASE__${url}`, ...(method === 'POST' && { body: { mode: 'raw', raw: 'x' } }) }, ...settings(values) });
const folder = (name, item, values) => ({ name, item, ...settings(values) });

export default [
  {
    name: 'request beats folder, inner folder beats outer, folder beats collection',
    collection: {
      ...settings(KEEP),
      item: [
        get('A'),
        get('B', PRUNE),
        folder('F', [get('C'), get('D', KEEP), folder('G', [get('E'), get('H', PRUNE)], KEEP), folder('I', [get('K')])], PRUNE),
      ],
    },
  },
  {
    name: 'each key inherits on its own',
    collection: {
      ...settings({ ...KEEP, disableUrlEncoding: true }),
      item: [
        folder('F', [{ ...get('A'), request: { ...get('A').request, url: '__BASE__/a?x=[1]"' } }], { disabledSystemHeaders: { 'cache-control': true } }),
        { ...get('B', { disableUrlEncoding: false }), request: { ...get('B').request, url: '__BASE__/b?x=[1]"' } },
      ],
    },
  },
  {
    name: 'a request\'s disabledSystemHeaders replaces the collection\'s instead of merging',
    collection: {
      ...settings({ disabledSystemHeaders: { accept: true, 'cache-control': true } }),
      item: [get('A'), get('B', { disabledSystemHeaders: { 'accept-encoding': true } }), get('C', { disabledSystemHeaders: {} })],
    },
  },
  {
    name: 'cookies disabled on a folder are neither sent nor stored inside it',
    replies: { '/dat': { headers: [['Set-Cookie', 'a=1; Path=/']] }, '/dat2': { headers: [['Set-Cookie', 'b=2; Path=/']] } },
    collection: { item: [visit('A', '/dat'), folder('F', [visit('B', '/dat2'), visit('C', '/c')], { disableCookies: true }), visit('D', '/d')] },
  },
  {
    name: 'unknown keys and empty objects change nothing',
    collection: { ...settings({ ...KEEP, khóaLạ: { a: 1 } }), item: [get('A', {}), folder('F', [get('B', { khóaKhác: [] })], {})] },
  },
  {
    name: 'null turns one key off, a null protocolProfileBehavior follows the collection',
    collection: { ...settings(KEEP), item: [get('A', { disableBodyPruning: null }), { ...get('B'), protocolProfileBehavior: null }] },
  },
];
