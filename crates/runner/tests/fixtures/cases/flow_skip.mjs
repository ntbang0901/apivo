// pm.execution.skipRequest: phần nào bị bỏ, phần nào vẫn chạy.
import { script } from '../helpers.mjs';

const get = (name, ...event) => ({ name, event, request: { method: 'GET', url: `__BASE__/${encodeURIComponent(name)}` } });
const before = (...lines) => script('prerequest', ...lines);
const after = (...lines) => script('test', ...lines);
const folder = (name, item, ...event) => ({ name, item, event });
const skip = 'pm.execution.skipRequest();';

export default [
  {
    name: 'bỏ request và script sau, giữ biến và test đã có, rồi tới request kế tiếp',
    collection: {
      event: [after("console.log('sau', pm.info.requestName);")],
      item: [
        get('A', before("pm.environment.set('x', 1); pm.test('đã chạy', () => {}); pm.execution.skipRequest(); pm.environment.set('x', 2); console.log('sau lời gọi');"), after("pm.test('không chạy', () => {});")),
        get('B', after("pm.test('x', () => pm.expect(pm.environment.get('x')).to.equal(1));")),
      ],
    },
  },
  {
    name: 'collection bỏ request theo tên thì script của folder và request không chạy',
    collection: {
      event: [before("console.log('collection'); if (pm.info.requestName === 'A') pm.execution.skipRequest();"), before("console.log('collection, script thứ hai');")],
      item: [folder('F', [get('A', before("console.log('A');")), get('B', before("console.log('B');"))], before("console.log('F');"))],
    },
  },
  {
    name: 'folder bỏ mọi request bên trong',
    collection: { item: [folder('F', [get('A'), folder('G', [get('B')])], before(skip)), get('C')] },
  },
  {
    name: 'nhảy đặt trước khi bỏ thì vẫn có tác dụng',
    collection: {
      item: [
        get('A', before("pm.execution.setNextRequest('C');", skip)),
        get('B'),
        get('C', before("pm.execution.setNextRequest(null);", skip)),
        get('D'),
      ],
    },
  },
  {
    name: 'nhảy đặt sau khi bỏ thì không có tác dụng',
    collection: { item: [get('A', before(skip, "pm.execution.setNextRequest('C');")), get('B'), get('C')] },
  },
  {
    name: 'nhảy ở script cấp trên, bỏ ở script cấp dưới',
    collection: { event: [before("if (pm.info.requestName === 'A') pm.execution.setNextRequest('C');")], item: [get('A', before(skip)), get('B'), get('C')] },
  },
  {
    name: 'bỏ theo dữ liệu của từng vòng',
    data: [{ bỏ: true }, { bỏ: false }, { bỏ: 1 }],
    collection: { item: [get('A', before("if (pm.iterationData.get('bỏ')) pm.execution.skipRequest();")), get('B')] },
  },
  {
    name: 'bỏ trong pm.test và trong setTimeout',
    collection: {
      item: [
        get('A', before("pm.test('t', () => { pm.execution.skipRequest(); }); console.log('A');")),
        get('B', before("setTimeout(() => { pm.execution.skipRequest(); console.log('trong hẹn giờ'); }, 5); console.log('B');")),
        get('C'),
      ],
    },
  },
  {
    name: 'request gọi bằng pm.sendRequest trước khi bỏ thì vẫn được gửi, nhưng không gọi lại script',
    replies: { '/log': { body: 'đã ghi', delay: 50 } },
    collection: { item: [get('A', before("pm.sendRequest('__BASE__/log', () => console.log('trả lời'));", skip)), get('B')] },
  },
  {
    name: 'gọi trong script sau khi gửi thì script lỗi',
    collection: { item: [get('A', after("pm.execution.skipRequest(); console.log('còn chạy');")), get('B')] },
  },
  {
    name: 'request bị bỏ không gửi cả khi URL sai, và không tính là lỗi mạng',
    collection: { item: [{ ...get('A', before(skip)), request: 'http://127.0.0.1:1/' }, get('B')] },
  },
];
