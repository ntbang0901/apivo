// Script chạy trước khi gửi gán giá trị rỗng cho từng phần của request.
import { script } from '../helpers.mjs';

const edit = (name, code, request) => ({ name, event: [script('prerequest', ...[code].flat())], request });
const header = Object.entries({ 'X-One': '1', 'X-Two': '2', 'X-Three': '3' }).map(([key, value]) => ({ key, value }));

export default [
  {
    name: 'gán url, method, headers bằng biến chưa có giá trị thì phần đó thành rỗng, không giữ giá trị cũ',
    why: 'Postman không có mã lỗi cho URL trống; s1post ghi rõ lý do không gửi',
    ours: ({ networkErrors }) => {
      networkErrors[0].code = 'URL trống';
    },
    collection: {
      item: ['url', 'method', 'headers'].map((part) =>
        edit(part, `pm.request.${part} = pm.environment.get('khong_co');`, { method: 'PATCH', url: '__BASE__/a', header }),
      ),
    },
  },
  {
    name: 'gán body bằng null hay chuỗi rỗng thì không gửi body, xóa hẳn body hay gán auth rỗng thì vẫn gửi như cũ',
    collection: {
      item: ["pm.request.body = null;", "pm.request.body = '';", 'delete pm.request.body;', 'pm.request.body = undefined;', 'pm.request.auth = null;'].map((code) => ({
        name: code,
        event: [script('prerequest', code), script('test', "console.log(pm.request.body && pm.request.body.raw, pm.request.auth && pm.request.auth.type);")],
        request: {
          method: 'POST',
          url: '__BASE__/a',
          auth: { type: 'bearer', bearer: [{ key: 'token', value: 'cu' }] },
          body: { mode: 'raw', raw: 'noi dung' },
        },
      })),
    },
  },
  {
    name: 'phần đã gán rỗng thì script sau cùng request cũng thấy rỗng',
    collection: {
      event: [script('prerequest', "pm.request.body = null; pm.request.headers = null; pm.request.method = '';")],
      item: [
        {
          name: 'a',
          event: [script('prerequest', 'console.log(Boolean(pm.request.body && pm.request.body.raw), pm.request.headers.count()); pm.request.headers.add({ key: "X-Moi", value: "1" });')],
          request: { method: 'PUT', url: '__BASE__/a', header, body: { mode: 'raw', raw: 'noi dung' } },
        },
      ],
    },
  },
];
