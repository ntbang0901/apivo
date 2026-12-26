// pm.visualizer: mẫu, dữ liệu và tùy chọn nào tới được phần hiển thị của mỗi request.
import { script } from '../helpers.mjs';

const get = (name, ...codes) => ({ name, event: codes.map((code) => script('test', code)), request: `__BASE__/${name}` });
const one = (name, ...codes) => ({ name, collection: { item: [get('a', ...codes)] } });

export default [
  one('mẫu, dữ liệu, tùy chọn', "pm.visualizer.set('<b>{{a}}</b>', { a: pm.response.code, b: [1, null, { c: 'ổ' }] }, { noEscape: true });"),
  one('chỉ có mẫu', "pm.visualizer.set('<b>chữ</b>');"),
  one('gọi hai lần thì lấy lần sau', "pm.visualizer.set('một', { a: 1 }); pm.visualizer.set('hai');"),
  one('script sau thay phần hiển thị của script trước', "pm.visualizer.set('một', { a: 1 });", "pm.visualizer.set('hai', { b: 2 });"),
  one('script sau không gọi thì phần hiển thị còn nguyên', "pm.visualizer.set('một', { a: 1 });", '1;'),
  one('clear trong cùng script', "pm.visualizer.set('một', { a: 1 }); pm.visualizer.clear();"),
  one(
    'đối số sai kiểu thì ném lỗi',
    "for (const args of [[], [1], ['x', 1], ['x', {}, 1]]) { try { pm.visualizer.set(...args); console.log('được'); } catch (error) { console.log(error.message); } }",
  ),
  {
    name: 'mỗi request, mỗi vòng một phần hiển thị',
    iterations: 2,
    collection: { item: [get('a', "pm.visualizer.set('vòng {{i}}', { i: pm.info.iteration });"), get('b')] },
  },
];
