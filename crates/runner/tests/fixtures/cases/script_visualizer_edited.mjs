// pm.visualizer: mẫu, dữ liệu và tùy chọn nào tới được phần hiển thị của mỗi request.
import { script } from '../helpers.mjs';

const get = (name, ...codes) => ({ name, event: codes.map((code) => script('test', code)), request: `__BASE__/${name}` });
const one = (name, ...codes) => ({ name, collection: { item: [get('a', ...codes)] } });

export default [
  {
    ...one('sửa dữ liệu sau khi đã gọi', "const shown = { a: 1 }; pm.visualizer.set('một', shown); shown.a = 2;"),
    why: 'Bảng hiện đúng dữ liệu lúc gọi pm.visualizer.set; Postman giữ chính object đó nên sửa sau cũng đổi bảng',
    ours: ({ visualizers }) => { visualizers[0].data.a = 1; },
  },
];
