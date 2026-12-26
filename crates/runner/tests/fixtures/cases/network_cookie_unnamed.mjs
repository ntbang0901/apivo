// Set-Cookie: giữ cookie nào, gửi lại cho đường dẫn nào, theo thứ tự nào.
import { script } from '../helpers.mjs';

const show = script('test', 'console.log(pm.info.requestName, pm.cookies.toObject());');
const set = (...values) => ({ headers: values.map((value) => ['Set-Cookie', value]), body: 'xong' });
const get = (path) => ({ name: path, request: `__BASE__${path}` });
/** /dat/x/y đặt cookie; các đường dẫn sau cho thấy cookie nào được gửi lại. */
const one = (name, values, paths = ['/dat/x/z'], more = {}) => ({
  name,
  replies: { '/dat/x/y': set(...values), ...Object.fromEntries(paths.map((path) => [path, { body: 'xong' }])) },
  collection: { event: [show], item: ['/dat/x/y', ...paths].map(get) },
  ...more,
});

export default [
  one('cookie không tên: vẫn gửi lại nhưng script không thấy', ['a=1', 'c', '=d']),
];
