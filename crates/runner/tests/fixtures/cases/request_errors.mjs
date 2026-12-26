// Request dựng được nhưng gửi hỏng: mã lỗi, và script test vẫn chạy, vẫn đổi được request kế tiếp.
import { script } from '../helpers.mjs';

const after = script('test', "console.log('đã chạy test', typeof pm.response?.code); pm.test('luôn đạt', () => {}); pm.test('có response', () => pm.response.to.have.status(200)); pm.environment.set('done', 1); pm.execution.setNextRequest('cuối');");
const flow = (name, request) => ({
  name,
  environment: { base: '__BASE__' },
  collection: { item: [{ name: 'hỏng', event: [after], request }, { name: 'bị bỏ qua', request: '{{base}}/bo-qua' }, { name: 'cuối', request: '{{base}}/cuoi' }] },
});
const get = (url, ...header) => ({ method: 'GET', url, header });

export default [
  flow('nối không được', get('http://127.0.0.1:1/x')),
  flow('tên header có dấu cách', get('{{base}}/x', { key: 'a b', value: '1' })),
  flow('tên header có chữ tiếng Việt', get('{{base}}/x', { key: 'tên', value: '1' })),
  flow('giá trị header có xuống dòng', get('{{base}}/x', { key: 'a', value: '1\n2' })),
  flow('method có dấu cách ở giữa', { method: 'A B', url: '{{base}}/x' }),
  flow('method có chữ tiếng Việt', { method: 'GỬI', url: '{{base}}/x' }),
];
