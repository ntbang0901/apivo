// Set-Cookie: which cookies are kept, which paths get them back, in which order.
import { script } from '../helpers.mjs';

const show = script('test', 'console.log(pm.info.requestName, pm.cookies.toObject());');
const set = (...values) => ({ headers: values.map((value) => ['Set-Cookie', value]), body: 'xong' });
const get = (path) => ({ name: path, request: `__BASE__${path}` });
/** /dat/x/y sets cookies; the following paths show which are sent back. */
const one = (name, values, paths = ['/dat/x/z'], more = {}) => ({
  name,
  replies: { '/dat/x/y': set(...values), ...Object.fromEntries(paths.map((path) => [path, { body: 'xong' }])) },
  collection: { event: [show], item: ['/dat/x/y', ...paths].map(get) },
  ...more,
});

export default [
  one('nameless cookie: still sent back but scripts do not see it', ['a=1', 'c', '=d']),
];
