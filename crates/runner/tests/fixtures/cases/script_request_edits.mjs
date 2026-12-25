// Script chạy trước khi gửi sửa url, query, header, method; request trên dây phải đúng như đã sửa.
import { script } from '../helpers.mjs';

const edit = (name, code, request) => ({ name, event: [script('prerequest', ...[code].flat())], request });
const header = Object.entries({ 'X-One': '1', 'X-Two': '2', 'X-Three': '3' }).map(([key, value]) => ({ key, value }));

export default [
  {
    name: 'bật và tắt header bằng upsert có disabled',
    collection: {
      item: [
        edit('tắt', "pm.request.headers.upsert({ key: 'X-One', value: '1', disabled: true });", { method: 'GET', url: '__BASE__/a', header }),
        edit('bật', "pm.request.headers.upsert({ key: 'X-Off', value: '2', disabled: false });", {
          method: 'GET',
          url: '__BASE__/a',
          header: [{ key: 'X-Off', value: '1', disabled: true }],
        }),
      ],
    },
  },
  {
    name: 'danh sách header và query: chèn ở vị trí 0, gán pm.request.header, giá trị null, assimilate bằng chuỗi',
    collection: {
      item: [
        edit('header insert', "pm.request.headers.insert({ key: 'X-Dau', value: '0' }, 0);", { method: 'GET', url: '__BASE__/a', header }),
        edit('query insert', "pm.request.url.query.insert({ key: 'dau', value: '0' }, 0);", '__BASE__/a?a=1&b=2'),
        edit('gán header', "pm.request.header = [{ key: 'X-Moi', value: '1' }];", { method: 'GET', url: '__BASE__/a', header }),
        edit('null', "pm.request.headers.add({ key: 'X-Null', value: null });", '__BASE__/a'),
        edit('assimilate', "pm.request.url.query.assimilate('c=4');", '__BASE__/a?a=1'),
      ],
    },
  },
  {
    name: 'script thêm header trùng tên với header đã gõ nhưng khác chữ hoa chữ thường',
    collection: { item: [edit('add', "pm.request.headers.add({ key: 'x-one', value: 'moi' });", { method: 'GET', url: '__BASE__/a', header })] },
  },
];
