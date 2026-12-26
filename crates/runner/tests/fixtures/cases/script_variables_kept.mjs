// Biến ở mọi phạm vi khi script đổi nó giữa nhiều request và nhiều vòng: phần nào được giữ, phần nào mất, kiểu dữ liệu ra sao.
import { script } from '../helpers.mjs';

const get = (name, events, request = `__BASE__/${name}`) => ({
  name,
  event: Object.entries(events).map(([listen, code]) => script(listen, ...[code].flat())),
  request,
});

export default [
  {
    name: 'sửa object lấy ra từ biến mà không set lại thì biến không đổi',
    environment: { list: [1, 2] },
    collection: {
      item: [
        get(
          'a',
          { prerequest: "const list = pm.environment.get('list'); list.push(3); pm.variables.set('body', JSON.stringify(list));", test: "console.log(pm.environment.get('list'));" },
          { method: 'POST', url: '__BASE__/a', body: { mode: 'raw', raw: '{{body}}' } },
        ),
        get('b', { test: "console.log(pm.environment.get('list'));" }, { method: 'POST', url: '__BASE__/b', body: { mode: 'raw', raw: '{{list}}' } }),
      ],
    },
  },
  {
    name: 'sửa qua danh sách values thì replaceIn trong script đó cũng thấy bản đã sửa',
    environment: { a: 'cu', b: 'cu', c: 'cu', d: 'cu' },
    collection: {
      item: [
        get(
          'a',
          {
            prerequest: [
              "const { values } = pm.environment; values.upsert({ key: 'a', value: 'moi' }); values.one('b').value = 'moi'; values.one('c').set('moi');",
              "console.log(pm.environment.replaceIn('{{a}} {{b}} {{c}} {{d}}'), pm.variables.replaceIn('{{a}} {{d}}'));",
            ],
          },
          '__BASE__/a?a={{a}}&b={{b}}&c={{c}}&d={{d}}',
        ),
      ],
    },
  },
  {
    name: 'sửa qua danh sách values thì chỉ script đó thấy, vì chỉ set, unset và clear mới được lưu',
    environment: { x: 'cu', y: 'giu' },
    globals: { g: 'cu' },
    collection: {
      item: [
        get('a', {
          prerequest: [
            "pm.environment.values.each((variable) => { variable.value = 'moi'; }); pm.environment.values.add({ key: 'them', value: 1 }); pm.globals.values.clear();",
            "console.log(pm.environment.get('x'), pm.globals.get('g'));",
          ],
        }),
        get('b', {}, '__BASE__/b?x={{x}}&y={{y}}&g={{g}}&them={{them}}'),
      ],
    },
  },
  {
    name: 'pm.iterationData set và unset chỉ có tác dụng trong script đó',
    data: [{ x: 'mot' }, { x: 'hai' }],
    collection: {
      item: [
        get('a', { prerequest: "pm.iterationData.set('x', 'sua'); console.log(pm.iterationData.get('x'), pm.variables.get('x'));", test: "console.log(pm.iterationData.get('x'));" }, '__BASE__/a?x={{x}}'),
        get('b', { prerequest: "pm.iterationData.unset('x'); console.log(pm.iterationData.has('x'));" }, '__BASE__/b?x={{x}}'),
        get('c', {}, '__BASE__/c?x={{x}}'),
      ],
    },
  },
];
