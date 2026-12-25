// setNextRequest: nhảy tới đâu, khi nào dừng vòng, và giá trị nào thắng khi có nhiều script cùng đặt.
import { script } from '../helpers.mjs';

const get = (name, ...event) => ({ name, event, request: { method: 'GET', url: `__BASE__/${encodeURIComponent(name)}` } });
const before = (...lines) => script('prerequest', ...lines);
const after = (...lines) => script('test', ...lines);
const next = (target) => `pm.execution.setNextRequest(${JSON.stringify(target)});`;
const folder = (name, item, ...event) => ({ name, item, event });

export default [
  {
    name: 'nhảy tới theo tên, qua cả folder khác, rồi đi tiếp từ chỗ mới',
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
    name: 'nhảy theo id, id thắng tên',
    collection: {
      item: [
        { id: 'id-a', ...get('A', after(next('id-c'))) },
        { id: 'id-b', ...get('B') },
        { id: 'id-c', ...get('C', after(next('D'), 'console.log(pm.info.requestId);')) },
        { id: 'id-d', ...get('D', after(next(null))) },
        // Tên của request này trùng id của request khác.
        { id: 'D', ...get('E', after(next('id-d'))) },
      ],
    },
  },
  {
    name: 'nhảy bằng chính pm.info.requestId để chạy lại request đang chạy',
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
    name: 'null dừng vòng này, vòng sau vẫn chạy',
    iterations: 2,
    collection: { item: [get('A'), folder('F', [get('B', after(next(null))), get('C')]), get('D')] },
  },
  {
    name: 'tên không có thì dừng vòng này, vòng sau vẫn chạy',
    iterations: 2,
    warnings: Array(2).fill('setNextRequest chỉ tới "không có" nhưng lần chạy này không có request đó, nên vòng lặp dừng ở đây'),
    collection: { item: [get('A', after(next('không có'))), get('B')] },
  },
  {
    name: 'tên folder, đường dẫn, sai chữ hoa hay thừa dấu cách đều là tên không có',
    data: ['F', 'F/B', 'b', ' B ', 'C'].map((target) => ({ target })),
    collection: {
      item: [get('A', after("pm.execution.setNextRequest(pm.iterationData.get('target'));")), folder('F', [get('B')]), get('C')],
    },
  },
  {
    name: 'tên trùng thì tới request cuối cùng có tên đó',
    collection: { item: [get('A', after(next('X'))), get('X'), folder('F', [get('X'), get('B')]), folder('G', [{ ...get('X'), request: '__BASE__/cuoi' }]), get('C')] },
  },
  {
    name: 'nhảy lùi tạo vòng lặp, thoát bằng biến đếm',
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
    name: 'đặt trong script trước khi gửi thì request này vẫn gửi rồi mới nhảy',
    collection: { item: [get('A', before(next('C')), after("console.log('đã gửi', pm.response.code);")), get('B'), get('C')] },
  },
  {
    name: 'script chạy sau thắng script chạy trước',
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
    name: 'gọi nhiều lần trong một script thì lần cuối thắng, null cũng tính',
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
    name: 'giá trị không phải chữ: undefined là không đặt, giá trị rỗng hay sai là dừng, còn lại đổi ra chữ',
    data: [{}, { v: '' }, { v: 0 }, { v: false }, { v: {} }, { v: 1 }, { v: true }, { v: ['C'] }],
    collection: { item: [get('A', after("pm.execution.setNextRequest(pm.iterationData.get('v'));")), get('B'), get('C'), get('1'), get('true')] },
  },
  {
    name: 'null đặt trước, script sau không nói gì thì vẫn dừng',
    collection: { item: [get('A', before(next(null)), after("pm.test('đã gửi', () => pm.response.to.have.status(200));")), get('B')] },
  },
  {
    name: 'cách gọi cũ postman.setNextRequest',
    collection: { item: [get('A', after("postman.setNextRequest('C');")), get('B'), get('C', after('postman.setNextRequest(null);')), get('D')] },
  },
  {
    name: 'script lỗi sau khi đặt thì vẫn nhảy',
    collection: { item: [get('A', after(next('C'), 'không_có();')), get('B'), get('C', before(next('E'), "throw new Error('hỏng');")), get('D'), get('E')] },
  },
  {
    name: 'đặt trong pm.test hỏng và trong setTimeout',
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
    name: 'đặt sau await ở ngoài cùng',
    newman: 'Newman 6.2.3 không cho await ở ngoài cùng của script',
    collection: { item: [get('A', after('await new Promise((done) => setTimeout(done, 5));', next('C'))), get('B'), get('C')] },
  },
  {
    name: 'đặt trong callback của pm.sendRequest',
    collection: { item: [get('A', before("pm.sendRequest('__BASE__/con', () => pm.execution.setNextRequest('C'));")), get('B'), get('C')] },
  },
  {
    name: 'request không gửi được vẫn nhảy theo script',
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
