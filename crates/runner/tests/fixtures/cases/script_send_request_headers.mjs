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
    name: 'header dạng object có giá trị null hay undefined thì không gửi header đó',
    environment,
    collection: {
      item: [chain("{ url: base + '/h', header: { 'X-A': '1', 'X-B': undefined, 'X-C': null } }")],
    },
  },
  {
    name: 'header trùng tên khác chữ hoa thường, giá trị là chữ rỗng và object Header có giá trị null',
    environment,
    collection: {
      item: [chain("{ url: base + '/h', header: { 'x-a': '1', 'X-A': '2', 'X-Rong': '' } }", "{ url: base + '/h', header: [{ key: 'X-Null', value: null }, { key: 'X-Tat', value: '1', disabled: true }] }")],
    },
  },
  {
    name: 'gửi lại với header của request vừa gửi: không chép độ dài và host cũ',
    why: 'Postman bỏ hết header khi header là pm.request.headers; s1post gửi chúng, trừ Content-Length và Host của request cũ',
    ours: ({ requests }) => {
      const { headers } = requests[1];
      const [host] = headers.splice(2, 1);
      headers.unshift(['X-A', '1'], ['Content-Type', 'text/plain']);
      headers.push(host);
    },
    environment,
    collection: {
      item: [
        get('a', 'test', "pm.sendRequest({ url: base + '/lai', method: 'GET', header: pm.request.headers }, (error, response) => console.log(error, response.code));", {
          method: 'POST',
          url: '{{base}}/a',
          header: [{ key: 'X-A', value: '1' }],
          body: { mode: 'raw', raw: 'nội dung' },
        }),
      ],
    },
  },
];
