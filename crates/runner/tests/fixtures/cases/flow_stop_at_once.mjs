// stopOnFailure (Newman: --bail failure): cái gì tính là hỏng, dừng ngay ở đâu, phần nào vẫn chạy nốt.
import { script } from '../helpers.mjs';

const get = (name, ...event) => ({ name, event, request: { method: 'GET', url: `__BASE__/${encodeURIComponent(name)}` } });
const before = (...lines) => script('prerequest', ...lines);
const after = (...lines) => script('test', ...lines);
const folder = (name, item, ...event) => ({ name, item, event });
const fail = "pm.test('hỏng', () => pm.expect(1).to.equal(2));";
const log = (text) => `console.log('${text}');`;
const stop = { stopOnFailure: true };
const broken = 'http://127.0.0.1:1/';

export default [
  {
    ...stop,
    name: 'test hỏng ở script của collection thì script của folder và request không chạy',
    collection: {
      event: [after(fail, log('collection')), after(log('collection, script thứ hai'))],
      item: [folder('F', [get('A', after(log('A')))], after(log('F'))), get('B')],
    },
  },
  {
    ...stop,
    name: 'test hỏng trong script trước thì không gửi request',
    collection: { event: [before(fail, log('collection'))], item: [get('A', before(log('A')), after(log('sau'))), get('B')] },
  },
  {
    ...stop,
    name: 'script trước bị lỗi thì không gửi request',
    collection: { item: [get('A', before(log('A'), 'không_có();'), after(log('sau'))), get('B')] },
  },
  {
    ...stop,
    name: 'script sau bị lỗi thì script cấp dưới không chạy',
    collection: { event: [after('không_có();')], item: [get('A', after(log('A'))), get('B')] },
  },
  {
    ...stop,
    name: 'request không gửi được thì dừng',
    collection: { event: [after(log('collection'))], item: [{ ...get('A', after(log('A'))), request: broken }, get('B')] },
  },
];
