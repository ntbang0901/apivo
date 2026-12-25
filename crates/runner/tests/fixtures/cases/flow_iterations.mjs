// Vòng lặp và dữ liệu: mỗi vòng dùng dòng nào, cái gì được giữ sang vòng sau, và nhảy request giữa các vòng.
import { script } from '../helpers.mjs';

const get = (name, ...event) => ({ name, event, request: { method: 'GET', url: `__BASE__/${encodeURIComponent(name)}` } });
const before = (...lines) => script('prerequest', ...lines);
const after = (...lines) => script('test', ...lines);
const next = (target) => `pm.execution.setNextRequest(${JSON.stringify(target)});`;
const url = (item, path) => ({ ...item, request: { method: 'GET', url: `__BASE__${path}` } });

export default [
  {
    name: 'mỗi dòng dữ liệu là một vòng, script biết đang ở vòng nào',
    data: [{ x: 'một', n: 1 }, { x: 'hai', n: 2.5, thêm: true }],
    collection: {
      event: [before('console.log(pm.info.iteration, pm.info.iterationCount, pm.iterationData.toObject());')],
      item: [url(get('A'), '/a/{{x}}/{{n}}'), url(get('B'), '/b/{{thêm}}')],
    },
  },
  {
    name: 'nhiều vòng hơn số dòng thì dùng lại dòng cuối',
    data: [{ x: 1 }, { x: 2 }],
    iterations: 4,
    collection: { item: [url(get('A', after("console.log(pm.info.iterationCount, pm.iterationData.get('x'));")), '/{{x}}')] },
  },
  {
    name: 'ít vòng hơn số dòng thì các dòng sau không chạy',
    data: [{ x: 1 }, { x: 2 }, { x: 3 }],
    iterations: 2,
    collection: { item: [url(get('A', after('console.log(pm.info.iterationCount);')), '/{{x}}')] },
  },
  {
    name: 'nhiều vòng mà không có dữ liệu',
    iterations: 3,
    collection: { item: [url(get('A', before('console.log(pm.info.iteration, pm.info.iterationCount, pm.iterationData.toObject());')), '/{{x}}')] },
  },
  {
    name: 'ô có ở dòng trước không còn ở dòng sau',
    environment: { x: 'env', y: 'env' },
    data: [{ x: 1, y: 1 }, { x: 2 }, { y: 3 }, {}],
    collection: { item: [url(get('A', after("console.log(pm.iterationData.has('x'), pm.variables.get('y'));")), '/{{x}}/{{y}}')] },
  },
  {
    name: 'biến script đặt được giữ sang vòng sau ở mọi phạm vi, biến cục bộ che dữ liệu',
    data: [{ x: 'dòng 1' }, { x: 'dòng 2' }],
    collection: {
      variable: [{ key: 'c', value: 0 }],
      item: [
        url(get('A'), '/{{x}}/{{l}}/{{e}}/{{g}}/{{c}}'),
        get('B', after(
          "if (pm.info.iteration > 0) return;",
          "pm.variables.set('l', 'cục bộ'); pm.environment.set('e', 'env'); pm.globals.set('g', 'glob'); pm.collectionVariables.set('c', 1);",
          "pm.variables.set('x', 'che');",
        )),
      ],
    },
  },
  {
    name: 'null dừng vòng có dữ liệu, vòng sau dùng dòng kế tiếp',
    data: [{ x: 1 }, { x: 2 }, { x: 3 }],
    collection: {
      item: [url(get('A', after("if (pm.iterationData.get('x') === 2) pm.execution.setNextRequest(null);")), '/a/{{x}}'), url(get('B'), '/b/{{x}}')],
    },
  },
  {
    name: 'nhảy lùi trong một vòng vẫn dùng đúng dòng của vòng đó',
    data: [{ lần: 1 }, { lần: 3 }],
    iterations: 3,
    collection: {
      item: [
        get('A', before("pm.variables.set('n', 0);")),
        url(get('B', before("pm.variables.set('n', pm.variables.get('n') + 1);"), after("if (pm.variables.get('n') < pm.iterationData.get('lần')) pm.execution.setNextRequest('B');")), '/b/{{n}}/{{lần}}'),
        get('C'),
      ],
    },
  },
  {
    name: 'nhảy ở request cuối cùng quay lại đầu, không tính là vòng mới',
    iterations: 2,
    collection: {
      variable: [{ key: 'đã quay', value: '' }],
      item: [
        get('A', after('console.log(pm.info.iteration);')),
        get('B', after("if (!pm.collectionVariables.get('đã quay')) { pm.collectionVariables.set('đã quay', 'rồi'); pm.execution.setNextRequest('A'); }")),
      ],
    },
  },
  {
    name: 'đặt request kế tiếp ở cuối vòng không ảnh hưởng vòng sau',
    iterations: 2,
    collection: { item: [get('A'), get('B', after(next(null)))] },
  },
  {
    name: 'dữ liệu có đủ kiểu giá trị',
    data: [{ chữ: 'a b', số: 0, lẻ: 0.5, đúng: true, sai: false, rỗng: '', mảng: [1, 'hai'] }],
    collection: {
      item: [url(get('A', before('console.log(pm.iterationData.toObject());', "console.log(typeof pm.iterationData.get('số'), typeof pm.iterationData.get('sai'), pm.iterationData.get('không có'));")), '/{{chữ}}/{{số}}/{{lẻ}}/{{đúng}}/{{sai}}/[{{rỗng}}]/{{mảng}}')],
    },
  },
  {
    name: 'mảng dữ liệu rỗng chạy một vòng',
    data: [],
    collection: { item: [get('A', before('console.log(pm.info.iterationCount, pm.iterationData.toObject());'))] },
  },
];
