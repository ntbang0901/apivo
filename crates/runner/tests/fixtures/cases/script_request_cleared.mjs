// Script chạy trước khi gửi gán giá trị rỗng, xóa thuộc tính, và thêm header trùng tên khác chữ hoa thường.
import { script } from '../helpers.mjs';

const header = [{ key: 'X-One', value: '1' }, { key: 'X-Two', value: '2' }];
const raw = { mode: 'raw', raw: 'có' };
const edit = (code, own = {}) => ({
  name: code,
  event: [script('prerequest', code)],
  request: { method: 'POST', url: '__BASE__/a', header, body: raw, ...own },
});
const list = (name, ...item) => ({ name, collection: { item } });

export default [
  {
    ...list('bỏ url thì không gửi', ...["= ''", '= null'].map((value) => edit(`pm.request.url ${value};`)), edit('delete pm.request.url;')),
    why: 'Postman không có mã lỗi cho URL trống; s1post ghi rõ lý do không gửi',
    ours: ({ networkErrors }) => {
      for (const error of networkErrors) error.code = 'URL trống';
    },
  },
  list('bỏ method thì gửi GET', edit('pm.request.method = null;'), edit('delete pm.request.method;')),
  list('bỏ headers thì mất hết header đã gõ', edit('pm.request.headers = null;'), edit('delete pm.request.headers;'), edit('pm.request.headers.clear();'), edit('pm.request.header = [];')),
  list(
    'body: null và chuỗi rỗng thì bỏ, undefined và delete thì giữ',
    edit('pm.request.body = null;'),
    edit("pm.request.body = '';"),
    edit('pm.request.body = undefined;'),
    edit('delete pm.request.body;'),
  ),
  list(
    'gán auth bằng giá trị rỗng thì vẫn giữ auth cũ',
    ...['null', 'undefined', "''"].map((value) =>
      edit(`pm.request.auth = ${value};`, { auth: { type: 'basic', basic: [{ key: 'username', value: 'u' }, { key: 'password', value: 'p' }] } }),
    ),
  ),
  list(
    'header script thêm thay cho header cùng tên khác chữ hoa thường, ở đúng chỗ cũ',
    edit("pm.request.headers.add({ key: 'x-one', value: 'moi' });"),
    edit("pm.request.headers.add({ key: 'x-one', value: 'moi', disabled: true });"),
    edit("pm.request.headers.prepend({ key: 'x-two', value: 'moi' });"),
    edit("pm.request.headers.add({ key: 'x-one', value: 'a' }); pm.request.headers.add({ key: 'X-ONE', value: 'b' });"),
    edit("pm.request.headers.upsert({ key: 'x-one', value: 'moi' });"),
  ),
  list(
    'chèn header ở vị trí không có và gộp danh sách',
    edit("pm.request.headers.insertAfter({ key: 'X-Dau', value: '0' }, 'khong-co');"),
    edit("pm.request.headers.insert({ key: 'X-Cuoi', value: '0' }, 'khong-co');"),
    edit("pm.request.headers.assimilate([{ key: 'X-Moi', value: '3' }, { key: 'X-One', value: '4' }]);"),
    edit("pm.request.headers.assimilate({ 'X-Moi': '3' });"),
  ),
];
