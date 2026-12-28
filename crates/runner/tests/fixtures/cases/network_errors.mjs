// No response: which error code, whether the post-response script runs, which request is next.
import { script } from '../helpers.mjs';

const after = script('test', "pm.test('script sau có chạy', () => {});", 'console.log(pm.info.requestName, pm.response.code);');
const get = (name, url, own) => ({ name, request: { method: 'GET', url, ...own } });
const replies = { '/b': { body: 'xong' }, '/c': { body: 'xong' } };
const run = (...item) => ({ replies, collection: { event: [after], item: [...item, get('cuối', '__BASE__/c')] } });

export default [
  { name: 'cannot connect, wrong domain', ...run(get('A', 'http://127.0.0.1:1/x'), get('B', 'http://a..b/')) },
  {
    name: 'headers and methods with forbidden characters',
    ...run(
      get('A', '__BASE__/a', { header: [{ key: 'X-A', value: 'a\nb' }] }),
      get('B', '__BASE__/a', { header: [{ key: 'X A', value: '1' }] }),
      get('C', '__BASE__/a', { method: 'GE T' }),
    ),
  },
];
