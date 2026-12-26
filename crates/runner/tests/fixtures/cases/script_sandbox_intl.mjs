// Những gì có sẵn trong sandbox khi chạy thật: hàm của JavaScript, module, thư viện nạp từ biến.
import { script } from '../helpers.mjs';

const one = (name, code, extra = {}) => ({
  name,
  collection: { item: [{ name: 'a', event: [script('test', ...code)], request: '__BASE__/a' }] },
  ...extra,
});
/** Ghi giá trị của từng biểu thức; biểu thức nào bị lỗi thì ghi tên lỗi và chạy tiếp. */
const probe = (...expressions) =>
  expressions.map((code) => {
    const label = JSON.stringify(code);
    return `try { console.log(${label}, ${code}); } catch (error) { console.log(${label}, 'lỗi', error.name); }`;
  });

export default [
  {
    newman: 'Newman 6.2.3 không có Intl',
    ...one(
      'Intl: số, tiền và ngày theo kiểu Việt Nam',
      probe(
        'typeof Intl',
        "new Intl.NumberFormat('vi-VN').format(1234567.5)",
        "new Intl.NumberFormat('vi-VN', { style: 'currency', currency: 'VND' }).format(1234567)",
        "new Intl.DateTimeFormat('en-CA', { timeZone: 'Asia/Ho_Chi_Minh', year: 'numeric', month: '2-digit', day: '2-digit' }).format(new Date(0))",
        "['đ', 'b', 'á', 'a'].sort(new Intl.Collator('vi').compare).join('')",
      ),
    ),
  },
  {
    ...one('atob từ chối chữ base64 thừa một dấu bằng', probe("atob('YQ=')", "atob('YQ==')")),
    newman: 'atob của Newman 6.2.3 bỏ qua ký tự sai mà không báo',
  },
];
