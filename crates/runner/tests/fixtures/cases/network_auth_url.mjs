// Kiểu xác thực gửi được ngay, không phải chờ server hỏi: kế thừa, biến, đi cùng header gõ tay, script sửa.
import { script } from '../helpers.mjs';

const auth = (type, values) => ({ type, [type]: Object.entries(values).map(([key, value]) => ({ key, value })) });
const after = (...lines) => script('test', ...lines);
const get = (name, own, ...event) => ({ name, event, request: { method: 'GET', url: '__BASE__/a?q=1', ...own } });

export default [
  {
    name: 'sau khi gửi, pm.request.url có cả tham số do xác thực thêm vào',
    collection: {
      event: [after('console.log(pm.request.url.toString(), pm.request.url.query.toObject());')],
      item: [
        get('A', { auth: auth('apikey', { key: 'k', value: 'v', in: 'query' }) }),
        get('B', { auth: auth('oauth2', { accessToken: 'tok', addTokenTo: 'queryParams' }) }),
      ],
    },
  },
];
