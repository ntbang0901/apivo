// stopOnFailure (Newman: --bail failure): cái gì tính là hỏng, dừng ngay ở đâu, phần nào vẫn chạy nốt.
import { script } from '../helpers.mjs';

const get = (name, ...event) => ({ name, event, request: { method: 'GET', url: `__BASE__/${encodeURIComponent(name)}` } });
const before = (...lines) => script('prerequest', ...lines);
const after = (...lines) => script('test', ...lines);
const fail = "pm.test('hỏng', () => pm.expect(1).to.equal(2));";
const log = (text) => `console.log('${text}');`;
const stop = { stopOnFailure: true };
const broken = 'http://127.0.0.1:1/';

export default [
  {
    ...stop,
    name: 'test hỏng thì chạy hết script đó rồi dừng cả lần chạy',
    iterations: 2,
    collection: { item: [get('A', after("pm.test('đạt', () => {});", fail, "pm.test('sau chỗ hỏng', () => {});", log('hết script'))), get('B')] },
  },
  {
    ...stop,
    name: 'hỏng ở vòng sau thì các vòng sau nữa không chạy',
    data: [{ x: 1 }, { x: 2 }, { x: 3 }],
    collection: { item: [get('A', after("pm.test('x', () => pm.expect(pm.iterationData.get('x')).to.be.below(2));")), get('B')] },
  },
  {
    ...stop,
    name: 'hỏng thắng setNextRequest',
    collection: { item: [get('A', after("pm.execution.setNextRequest('C');", fail)), get('B'), get('C')] },
  },
  {
    ...stop,
    name: 'mã 500, test bị bỏ qua, request bị bỏ, console.error và pm.sendRequest lỗi đều không tính là hỏng',
    replies: { '/A': { status: 500 } },
    collection: {
      item: [
        get('A', after("pm.test.skip('bỏ qua', () => { throw new Error('x'); });")),
        get('B', before('pm.execution.skipRequest();')),
        get('C', after("console.error('lỗi'); pm.sendRequest('http://127.0.0.1:1/', (error) => console.log(error.code));")),
        get('D'),
      ],
    },
  },
  {
    ...stop,
    name: 'test hỏng trong setTimeout',
    collection: { item: [get('A', after("setTimeout(() => pm.test('muộn', () => { throw new Error('x'); }), 5);")), get('B')] },
  },
  {
    ...stop,
    name: 'lỗi ném ra trong setTimeout',
    why: 'Lỗi muộn cũng là lỗi script nên phải dừng. Postman báo lỗi đó rồi vẫn chạy tiếp',
    ours: ({ requests, items }) => {
      requests.pop();
      items.pop();
    },
    collection: { item: [get('A', after("setTimeout(() => { throw new Error('muộn'); }, 5);")), get('B')] },
  },
  {
    name: 'không bật thì mọi chỗ hỏng đều được chạy qua',
    collection: {
      item: [
        get('A', before(fail, 'không_có();'), after(fail)),
        { ...get('B', after(fail)), request: broken },
        get('C', after("setTimeout(() => { throw new Error('muộn'); }, 5);")),
        get('D', after("tests['cũ'] = false;", "tests['đạt'] = 1;")),
        get('E'),
      ],
    },
  },
];
