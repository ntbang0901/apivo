// Không có response: mã lỗi nào, script sau có chạy không, request kế tiếp là request nào.
import { script } from '../helpers.mjs';

const after = script('test', "pm.test('script sau có chạy', () => {});", 'console.log(pm.info.requestName, pm.response.code);');
const get = (name, url, own) => ({ name, request: { method: 'GET', url, ...own } });
const replies = { '/b': { body: 'xong' }, '/c': { body: 'xong' } };
const run = (...item) => ({ replies, collection: { event: [after], item: [...item, get('cuối', '__BASE__/c')] } });

export default [
  { name: 'không kết nối được, tên miền sai', ...run(get('A', 'http://127.0.0.1:1/x'), get('B', 'http://a..b/')) },
  {
    name: 'header và method chứa ký tự cấm',
    ...run(
      get('A', '__BASE__/a', { header: [{ key: 'X-A', value: 'a\nb' }] }),
      get('B', '__BASE__/a', { header: [{ key: 'X A', value: '1' }] }),
      get('C', '__BASE__/a', { method: 'GE T' }),
    ),
  },
];
