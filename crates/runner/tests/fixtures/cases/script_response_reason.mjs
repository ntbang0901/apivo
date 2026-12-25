// pm.response với response thật trên dây: mã, lý do, cỡ, body rỗng, JSON sai, nhị phân, bảng mã khác UTF-8, và khi hỏng mạng.
import { script } from '../helpers.mjs';

const type = (value) => ({ headers: [['Content-Type', value]] });
const label = 'console.log(pm.info.requestName);';
/** Mỗi câu trả lời là một request, cùng chạy một đoạn script. */
const each = (code, replies) => ({
  collection: {
    event: [script('test', label, ...[code].flat())],
    item: Object.keys(replies).map((name, at) => ({ name, request: `__BASE__/${at}` })),
  },
  replies: Object.fromEntries(Object.values(replies).map((reply, at) => [`/${at}`, reply])),
});

export default [
  {
    name: 'server không gửi lý do, mã mà Postman gọi tên khác',
    ...each('console.log(pm.response.status, pm.response.size().header);', {
      307: { status: 307, reason: '' },
      422: { status: 422, reason: '' },
      451: { status: 451, reason: '' },
    }),
  },
  {
    name: 'contentInfo của ảnh, PDF, file nén, Excel, CSS và JavaScript',
    newman: 'Newman 6.2.3 coi CSS là chữ thường',
    ...each('console.log(pm.response.contentInfo());', Object.fromEntries(
      ['image/png', 'application/pdf', 'application/zip', 'application/octet-stream', 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet', 'text/css', 'application/javascript', 'application/problem+json'].map((value) => [value, type(value)]),
    )),
  },
];
