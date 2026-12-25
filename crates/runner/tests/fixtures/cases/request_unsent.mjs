// Request không dựng được, nên chưa hề gửi: script test vẫn phải chạy như khi gửi hỏng.
import { script } from '../helpers.mjs';

const after = script('test', "console.log('đã chạy test', typeof pm.response?.code); pm.test('luôn đạt', () => {}); pm.test('có response', () => pm.response.to.have.status(200)); pm.environment.set('done', 1); pm.execution.setNextRequest('cuối');");
// Báo lỗi ngay thay vì thử nối là cố ý, nên chỉ mã lỗi được ghi theo s1post. Phần script vẫn theo Postman.
const flow = (name, url, reason) => ({
  name,
  why: 's1post báo lỗi ngay khi dựng URL, trước khi thử nối',
  ours: ({ networkErrors }) => { networkErrors[0].code = reason; },
  environment: { base: '__BASE__' },
  collection: { item: [{ name: 'hỏng', event: [after], request: { method: 'GET', url } }, { name: 'bị bỏ qua', request: '{{base}}/bo-qua' }, { name: 'cuối', request: '{{base}}/cuoi' }] },
});

export default [
  flow('máy chủ còn {{biến}}: script test vẫn chạy', '{{chua_khai_bao}}/x', 'URL không hợp lệ: tên máy chủ dùng biến chưa có giá trị: {{chua_khai_bao}}'),
  flow('URL trống: script test vẫn chạy', '', 'URL trống'),
];
