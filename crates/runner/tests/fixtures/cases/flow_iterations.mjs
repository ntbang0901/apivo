// Iterations and data: which row each iteration uses, what carries to the next, and request jumps between iterations.
import { script } from '../helpers.mjs';

const get = (name, ...event) => ({ name, event, request: { method: 'GET', url: `__BASE__/${encodeURIComponent(name)}` } });
const before = (...lines) => script('prerequest', ...lines);
const after = (...lines) => script('test', ...lines);
const next = (target) => `pm.execution.setNextRequest(${JSON.stringify(target)});`;
const url = (item, path) => ({ ...item, request: { method: 'GET', url: `__BASE__${path}` } });

export default [
  {
    name: 'each data row is one iteration and scripts know which one',
    data: [{ x: 'một', n: 1 }, { x: 'hai', n: 2.5, thêm: true }],
    collection: {
      event: [before('console.log(pm.info.iteration, pm.info.iterationCount, pm.iterationData.toObject());')],
      item: [url(get('A'), '/a/{{x}}/{{n}}'), url(get('B'), '/b/{{thêm}}')],
    },
  },
  {
    name: 'more iterations than rows reuse the last row',
    data: [{ x: 1 }, { x: 2 }],
    iterations: 4,
    collection: { item: [url(get('A', after("console.log(pm.info.iterationCount, pm.iterationData.get('x'));")), '/{{x}}')] },
  },
  {
    name: 'fewer iterations than rows skip the remaining rows',
    data: [{ x: 1 }, { x: 2 }, { x: 3 }],
    iterations: 2,
    collection: { item: [url(get('A', after('console.log(pm.info.iterationCount);')), '/{{x}}')] },
  },
  {
    name: 'several iterations without data',
    iterations: 3,
    collection: { item: [url(get('A', before('console.log(pm.info.iteration, pm.info.iterationCount, pm.iterationData.toObject());')), '/{{x}}')] },
  },
  {
    name: 'a cell of the previous row is gone in the next',
    environment: { x: 'env', y: 'env' },
    data: [{ x: 1, y: 1 }, { x: 2 }, { y: 3 }, {}],
    collection: { item: [url(get('A', after("console.log(pm.iterationData.has('x'), pm.variables.get('y'));")), '/{{x}}/{{y}}')] },
  },
  {
    name: 'variables set by scripts survive into the next iteration in every scope, locals shadow data',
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
    name: 'null ends an iteration with data, the next uses the following row',
    data: [{ x: 1 }, { x: 2 }, { x: 3 }],
    collection: {
      item: [url(get('A', after("if (pm.iterationData.get('x') === 2) pm.execution.setNextRequest(null);")), '/a/{{x}}'), url(get('B'), '/b/{{x}}')],
    },
  },
  {
    name: 'jumping back within an iteration still uses its row',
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
    name: 'jumping back to the start from the last request is not a new iteration',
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
    name: 'setting the next request at the end of an iteration does not affect the next one',
    iterations: 2,
    collection: { item: [get('A'), get('B', after(next(null)))] },
  },
  {
    name: 'data with every value type',
    data: [{ chữ: 'a b', số: 0, lẻ: 0.5, đúng: true, sai: false, rỗng: '', mảng: [1, 'hai'] }],
    collection: {
      item: [url(get('A', before('console.log(pm.iterationData.toObject());', "console.log(typeof pm.iterationData.get('số'), typeof pm.iterationData.get('sai'), pm.iterationData.get('không có'));")), '/{{chữ}}/{{số}}/{{lẻ}}/{{đúng}}/{{sai}}/[{{rỗng}}]/{{mảng}}')],
    },
  },
  {
    name: 'an empty data array runs one iteration',
    data: [],
    collection: { item: [get('A', before('console.log(pm.info.iterationCount, pm.iterationData.toObject());'))] },
  },
];
