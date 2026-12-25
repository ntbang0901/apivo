// setNextRequest: nhảy tới đâu, khi nào dừng vòng, và giá trị nào thắng khi có nhiều script cùng đặt.
import { script } from '../helpers.mjs';

const get = (name, ...event) => ({ name, event, request: { method: 'GET', url: `__BASE__/${encodeURIComponent(name)}` } });
const after = (...lines) => script('test', ...lines);
const next = (target) => `pm.execution.setNextRequest(${JSON.stringify(target)});`;

export default [
  {
    name: 'chuỗi rỗng là dừng, kể cả khi có request không tên',
    collection: { item: [get('A', after(next(''))), get('B'), { ...get(''), request: '__BASE__/khong-ten' }] },
  },
];
