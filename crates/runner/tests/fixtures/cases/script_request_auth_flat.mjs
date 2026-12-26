// Script chạy trước khi gửi sửa phần xác thực: sửa tại chỗ, thay cả auth, bỏ auth, và auth kế thừa từ collection.
import { script } from '../helpers.mjs';
const edit = (name, code, auth) => ({
  name,
  event: [script('prerequest', ...[code].flat())],
  request: { method: 'GET', url: '__BASE__/a', ...(auth && { auth }) },
});

export default [
  {
    name: 'authorizeUsing nhận một object có type và thông tin nằm cùng cấp',
    collection: {
      item: [
        edit('basic', "pm.request.authorizeUsing({ type: 'basic', username: 'u', password: 'p' });"),
        edit('bearer', "pm.request.authorizeUsing({ type: 'bearer', token: 't' });"),
        edit('apikey', "pm.request.authorizeUsing({ type: 'apikey', key: 'X-Key', value: 'v', in: 'header' });"),
      ],
    },
  },
];
