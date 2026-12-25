// pm.sendRequest: mọi cách gọi, mọi kiểu header và body, kết quả nhận về, lỗi mạng, và dùng kết quả cho request chính.
import { script } from '../helpers.mjs';

const base = "const base = pm.environment.get('base');";
const get = (name, listen, code, request = `{{base}}/${name}`) => ({ name, event: [script(listen, base, ...[code].flat())], request });
const before = (code) => get('chinh', 'prerequest', code, '{{base}}/chinh?t={{token}}');
const environment = { base: '__BASE__', x: 'gia-tri' };
/** Gửi lần lượt bằng callback, vì Newman 6.2.3 chưa có await nên không đối chiếu được. */
const chain = (...requests) => before(`const list = [${requests.join(', ')}]; const next = () => { if (list.length) pm.sendRequest(list.shift(), next); }; next();`);

export default [
  {
    name: 'body JSON có chú thích: chú thích bị bỏ trước khi gửi, như request thường',
    environment,
    collection: {
      item: [chain("{ url: base + '/b', method: 'POST', body: { mode: 'raw', raw: '{\"a\": 1 /* ghi chú */ }', options: { raw: { language: 'json' } } } }")],
    },
  },
];
