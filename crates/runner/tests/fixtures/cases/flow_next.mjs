// setNextRequest: where it jumps, when it ends the iteration, and which value wins when several scripts set it.
import { script } from '../helpers.mjs';

const get = (name, ...event) => ({ name, event, request: { method: 'GET', url: `__BASE__/${encodeURIComponent(name)}` } });
const before = (...lines) => script('prerequest', ...lines);
const after = (...lines) => script('test', ...lines);
const next = (target) => `pm.execution.setNextRequest(${JSON.stringify(target)});`;
const folder = (name, item, ...event) => ({ name, item, event });

export default [
  {
    name: 'jump by name across folders, then continue from there',
    collection: {
      item: [
        get('A', after(next('F'))),
        get('B'),
        folder('G', [get('C'), folder('H', [get('D')])]),
        folder('I', [get('E'), get('F'), get('K')]),
        get('L'),
      ],
    },
  },
  {
    name: 'jump by id, and id beats name',
    collection: {
      item: [
        { id: 'id-a', ...get('A', after(next('id-c'))) },
        { id: 'id-b', ...get('B') },
        { id: 'id-c', ...get('C', after(next('D'), 'console.log(pm.info.requestId);')) },
        { id: 'id-d', ...get('D', after(next(null))) },
        // This request's name equals another request's id.
        { id: 'D', ...get('E', after(next('id-d'))) },
      ],
    },
  },
  {
    name: 'jump with pm.info.requestId to rerun the current request',
    collection: {
      variable: [{ key: 'lần', value: 0 }],
      item: [
        get('A', after(
          "const n = Number(pm.collectionVariables.get('lần')) + 1;",
          "pm.collectionVariables.set('lần', n);",
          'if (n < 3) pm.execution.setNextRequest(pm.info.requestId);',
        )),
        get('B'),
      ],
    },
  },
  {
    name: 'null ends this iteration, the next still runs',
    iterations: 2,
    collection: { item: [get('A'), folder('F', [get('B', after(next(null))), get('C')]), get('D')] },
  },
  {
    name: 'an unknown name ends this iteration, the next still runs',
    iterations: 2,
    warnings: Array(2).fill('setNextRequest chỉ tới "không có" nhưng lần chạy này không có request đó, nên vòng lặp dừng ở đây'),
    collection: { item: [get('A', after(next('không có'))), get('B')] },
  },
  {
    name: 'a folder name, a path, wrong case or extra spaces are all unknown names',
    data: ['F', 'F/B', 'b', ' B ', 'C'].map((target) => ({ target })),
    collection: {
      item: [get('A', after("pm.execution.setNextRequest(pm.iterationData.get('target'));")), folder('F', [get('B')]), get('C')],
    },
  },
  {
    name: 'with repeated names, jump to the last request of that name',
    collection: { item: [get('A', after(next('X'))), get('X'), folder('F', [get('X'), get('B')]), folder('G', [{ ...get('X'), request: '__BASE__/cuoi' }]), get('C')] },
  },
  {
    name: 'jumping back makes a loop, left with a counter',
    collection: {
      item: [
        get('A'),
        folder('F', [
          get('B', before("pm.variables.set('n', (pm.variables.get('n') || 0) + 1);")),
          get('C', after("if (pm.variables.get('n') < 3) pm.execution.setNextRequest('B');")),
        ]),
        get('D'),
      ],
    },
  },
  {
    name: 'set in a pre-request script, this request is still sent before jumping',
    collection: { item: [get('A', before(next('C')), after("console.log('đã gửi', pm.response.code);")), get('B'), get('C')] },
  },
  {
    name: 'the later script beats the earlier one',
    collection: {
      event: [
        after("if (['A', 'C'].includes(pm.info.requestName)) pm.execution.setNextRequest('C');"),
        before("if (pm.info.requestName === 'E') pm.execution.setNextRequest('A');"),
      ],
      item: [
        folder('F', [get('A', before(next('B')), after('1;')), get('B')], after("if (pm.info.requestName === 'A') console.log('folder');")),
        folder('G', [get('C', after(next('E'))), get('D')], after(next('D'))),
        get('E', after(next(null))),
        get('H'),
      ],
    },
  },
  {
    name: 'with several calls in one script the last wins, null included',
    data: [{ first: 'C', last: 'D' }, { first: 'D', last: null }, { first: null, last: 'C' }],
    collection: {
      item: [
        get('A', after("pm.execution.setNextRequest(pm.iterationData.get('first'));", "pm.execution.setNextRequest(pm.iterationData.get('last'));")),
        get('B'),
        get('C'),
        get('D'),
      ],
    },
  },
  {
    name: 'non-text values: undefined sets nothing, empty or falsy stops, the rest become text',
    data: [{}, { v: '' }, { v: 0 }, { v: false }, { v: {} }, { v: 1 }, { v: true }, { v: ['C'] }],
    collection: { item: [get('A', after("pm.execution.setNextRequest(pm.iterationData.get('v'));")), get('B'), get('C'), get('1'), get('true')] },
  },
  {
    name: 'null set earlier still stops when later scripts say nothing',
    collection: { item: [get('A', before(next(null)), after("pm.test('đã gửi', () => pm.response.to.have.status(200));")), get('B')] },
  },
  {
    name: 'the legacy call postman.setNextRequest',
    collection: { item: [get('A', after("postman.setNextRequest('C');")), get('B'), get('C', after('postman.setNextRequest(null);')), get('D')] },
  },
  {
    name: 'a script failing after setting it still jumps',
    collection: { item: [get('A', after(next('C'), 'không_có();')), get('B'), get('C', before(next('E'), "throw new Error('hỏng');")), get('D'), get('E')] },
  },
  {
    name: 'set inside a failing pm.test and inside setTimeout',
    collection: {
      item: [
        get('A', after("pm.test('hỏng', () => { pm.execution.setNextRequest('C'); pm.expect(1).to.equal(2); });")),
        get('B'),
        get('C', after("setTimeout(() => pm.execution.setNextRequest('E'), 5);")),
        get('D'),
        get('E'),
      ],
    },
  },
  {
    name: 'set after a top-level await',
    newman: 'Newman 6.2.3 does not allow top-level await in scripts',
    collection: { item: [get('A', after('await new Promise((done) => setTimeout(done, 5));', next('C'))), get('B'), get('C')] },
  },
  {
    name: 'set inside a pm.sendRequest callback',
    collection: { item: [get('A', before("pm.sendRequest('__BASE__/con', () => pm.execution.setNextRequest('C'));")), get('B'), get('C')] },
  },
  {
    name: 'a request that cannot be sent still jumps as the script says',
    collection: {
      item: [
        { ...get('A', before(next('C'))), request: 'http://127.0.0.1:1/' },
        get('B'),
        { ...get('C', after(next('A2'))), request: 'http://127.0.0.1:1/' },
        get('D'),
        get('A2'),
      ],
    },
  },
];
