// Script chạy trước khi gửi sửa body: sửa tại chỗ, thay cả body, đổi kiểu, thêm vào request chưa có body.
import { script } from '../helpers.mjs';

const edit = (name, code, body, header) => ({
  name,
  event: [script('prerequest', ...[code].flat())],
  request: { method: 'POST', url: '__BASE__/a', ...(header && { header }), ...(body && { body }) },
});
const raw = (text, language) => ({ mode: 'raw', raw: text, ...(language && { options: { raw: { language } } }) });

export default [
  {
    name: 'gán body bằng null hay chuỗi rỗng thì không gửi body',
    collection: { item: [edit('null', 'pm.request.body = null;', raw('có')), edit('rỗng', "pm.request.body = '';", raw('có'))] },
  },
];
