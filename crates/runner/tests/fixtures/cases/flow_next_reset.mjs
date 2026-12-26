// setNextRequest(undefined) bỏ lời gọi trước đó, kể cả lời gọi ở script trước của cùng request.
import { script } from '../helpers.mjs';

const flow = (name, ...events) => ({
  name,
  collection: { item: [{ name: 'A', event: events, request: '__BASE__/a' }, ...['B', 'C'].map((it) => ({ name: it, request: `__BASE__/${it}` }))] },
});

export default [
  flow('null rồi undefined trong một script', script('test', 'pm.execution.setNextRequest(null); pm.execution.setNextRequest(undefined);')),
  flow('tên rồi gọi không đối số', script('test', "pm.execution.setNextRequest('C'); pm.execution.setNextRequest();")),
  flow('đặt ở script trước, bỏ ở script sau', script('prerequest', 'pm.execution.setNextRequest(null);'), script('test', 'pm.execution.setNextRequest(undefined);')),
  flow('bỏ ở script trước, đặt ở script sau', script('prerequest', 'postman.setNextRequest(undefined);'), script('test', "postman.setNextRequest('C');")),
  {
    name: 'script của collection đặt null, script của request gọi undefined',
    collection: {
      event: [script('test', 'pm.execution.setNextRequest(null);')],
      item: [{ name: 'A', event: [script('test', 'pm.execution.setNextRequest(undefined);')], request: '__BASE__/a' }, { name: 'B', request: '__BASE__/b' }],
    },
  },
  flow('chỉ có undefined', script('test', 'postman.setNextRequest(undefined);')),
  flow('script sau không gọi thì lời gọi trước còn nguyên', script('prerequest', "postman.setNextRequest('C');"), script('test', 'pm.test("a", () => {});')),
];
