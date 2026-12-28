// stopOnFailure (`--bail failure` on the reference's command line): what counts as failed, where it stops at once, what still finishes.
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
    name: 'a failed test finishes its script, then stops the whole run',
    iterations: 2,
    collection: { item: [get('A', after("pm.test('đạt', () => {});", fail, "pm.test('sau chỗ hỏng', () => {});", log('hết script'))), get('B')] },
  },
  {
    ...stop,
    name: 'a failure in a later iteration stops the iterations after it',
    data: [{ x: 1 }, { x: 2 }, { x: 3 }],
    collection: { item: [get('A', after("pm.test('x', () => pm.expect(pm.iterationData.get('x')).to.be.below(2));")), get('B')] },
  },
  {
    ...stop,
    name: 'a failure beats setNextRequest',
    collection: { item: [get('A', after("pm.execution.setNextRequest('C');", fail)), get('B'), get('C')] },
  },
  {
    ...stop,
    name: 'status 500, skipped tests, skipped requests, console.error and pm.sendRequest errors are not failures',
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
    name: 'a failed test inside setTimeout',
    collection: { item: [get('A', after("setTimeout(() => pm.test('muộn', () => { throw new Error('x'); }), 5);")), get('B')] },
  },
  {
    ...stop,
    name: 'an error thrown inside setTimeout',
    why: 'a late error is still a script error and must stop. Postman reports it and keeps running',
    ours: ({ requests, items }) => {
      requests.pop();
      items.pop();
    },
    collection: { item: [get('A', after("setTimeout(() => { throw new Error('muộn'); }, 5);")), get('B')] },
  },
  {
    name: 'without the option every failure is run past',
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
