// Thứ tự request trong cây folder, thứ tự script của các cấp, và script của cấp nào thấy được gì.
import { script } from '../helpers.mjs';

const get = (name, ...event) => ({ name, event, request: { method: 'GET', url: `__BASE__/${encodeURIComponent(name)}` } });
const before = (...lines) => script('prerequest', ...lines);
const after = (...lines) => script('test', ...lines);
const folder = (name, item, more = {}) => ({ name, item, ...more });
/** Hai script chỉ ghi lại tên cấp của mình, để thấy thứ tự chạy. */
const say = (level) => [before(`console.log('trước ${level}');`), after(`console.log('sau ${level}');`)];

export default [
  {
    name: 'request và folder xen kẽ chạy từ trên xuống, folder rỗng bị bỏ qua',
    collection: {
      item: [
        get('A'),
        folder('trống', []),
        folder('F', [get('B'), folder('G', [get('C'), folder('trong', [folder('trống', [])])]), get('D')]),
        get('E'),
        folder('F', [get('B')]),
      ],
    },
  },
  {
    name: 'script chạy từ collection vào folder rồi tới request, cả trước và sau khi gửi',
    collection: {
      event: say('collection'),
      item: [folder('F', [folder('G', [get('A', ...say('A'))], { event: say('G') }), get('B')], { event: say('F') }), get('C', ...say('C'))],
    },
  },
  {
    name: 'một cấp có nhiều script cùng loại thì chạy lần lượt, script đã tắt thì không chạy',
    collection: {
      event: [before("console.log('1');"), after("console.log('4');"), before("console.log('2');"), after("console.log('5');")],
      item: [get('A', before("console.log('3');"), { ...after("console.log('đã tắt');"), disabled: true }, after("console.log('6');"))],
    },
  },
  {
    name: 'script lỗi không chặn script sau và không chặn request',
    collection: {
      event: [before("console.log(1); throw new Error('collection');"), after('không_có();')],
      item: [
        folder('F', [get('A', before("pm.test('A trước', () => {});"), after("pm.test('A sau', () => pm.response.to.have.status(200));"))], {
          event: [before("null.x;"), after("pm.test('F sau', () => { throw new TypeError('sai'); });")],
        }),
        get('B'),
      ],
    },
  },
  {
    name: 'script các cấp dùng chung biến cục bộ, biến khai báo bằng let thì không',
    collection: {
      event: [before("let riêng = 1; pm.variables.set('chung', 'c');"), after("pm.variables.set('chung', pm.variables.get('chung') + 1);")],
      item: [
        folder('F', [get('A', before("console.log(typeof riêng, pm.variables.get('chung'));"), after("console.log(pm.variables.get('chung'));"))], {
          event: [before("pm.variables.set('chung', pm.variables.get('chung') + 'f');")],
        }),
        get('B', before("console.log(pm.variables.get('chung'));")),
      ],
    },
  },
  {
    name: 'script cấp trên thấy tên, id, vị trí của request đang chạy',
    collection: {
      info: { name: 'Bộ' },
      event: [
        before("console.log(pm.info.eventName, pm.info.requestName, pm.info.requestId, pm.info.iteration, pm.info.iterationCount);"),
        after("console.log(pm.info.eventName, pm.execution.location, pm.execution.location.current);"),
      ],
      item: [
        folder('F', [{ id: 'mã-a', ...get('A', after('console.log(pm.execution.location, pm.execution.location.current);')) }], {
          event: [after('console.log(pm.execution.location.current);')],
        }),
      ],
    },
  },
  {
    name: 'script cấp trên sửa request thì script và request bên dưới thấy ngay',
    collection: {
      event: [before("pm.request.headers.add({ key: 'X-Cap', value: 'collection' });")],
      item: [
        folder('F', [get('A', before("console.log(pm.request.headers.get('X-Cap')); pm.request.headers.upsert({ key: 'X-Them', value: 'A' });")), get('B')], {
          event: [before("pm.request.headers.upsert({ key: 'X-Cap', value: pm.request.headers.get('X-Cap') + ' F' });")],
        }),
      ],
    },
  },
  {
    name: 'script sửa request chỉ có tác dụng trong lượt đó',
    iterations: 2,
    collection: { item: [get('A', before("if (pm.info.iteration === 0) { pm.request.url.path.push('them'); pm.request.method = 'POST'; }"))] },
  },
  {
    name: 'request không gửi được thì script sau vẫn chạy, rồi tới request kế tiếp',
    collection: {
      event: [after("console.log('collection', typeof pm.response);")],
      item: [{ ...get('A', after("console.log('A', typeof pm.response, typeof responseBody);")), request: 'http://127.0.0.1:1/' }, get('B')],
    },
  },
  {
    name: 'item thiếu tên, thiếu id, thiếu event vẫn chạy',
    why: 's1post coi request không có tên là có tên rỗng, giống biến không có value',
    ours: ({ items, console }) => {
      items[0] = items[1] = '0 ';
      console[0][1] = 'string';
    },
    collection: {
      item: [
        { request: '__BASE__/khong-ten', event: [after('console.log(typeof pm.info.requestName, typeof pm.info.requestId);')] },
        { name: null, request: '__BASE__/ten-null' },
        { name: 'chỉ có url', request: { url: '__BASE__/chi-url' } },
      ],
    },
  },
];
