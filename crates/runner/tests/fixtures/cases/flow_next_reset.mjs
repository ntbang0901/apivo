// setNextRequest(undefined) cancels the earlier call, including one in an earlier script of the same request.
import { script } from '../helpers.mjs';

const flow = (name, ...events) => ({
  name,
  collection: { item: [{ name: 'A', event: events, request: '__BASE__/a' }, ...['B', 'C'].map((it) => ({ name: it, request: `__BASE__/${it}` }))] },
});

export default [
  flow('null then undefined in one script', script('test', 'pm.execution.setNextRequest(null); pm.execution.setNextRequest(undefined);')),
  flow('a name then a call without arguments', script('test', "pm.execution.setNextRequest('C'); pm.execution.setNextRequest();")),
  flow('set in the pre-request script, cleared in the post-response one', script('prerequest', 'pm.execution.setNextRequest(null);'), script('test', 'pm.execution.setNextRequest(undefined);')),
  flow('cleared in the pre-request script, set in the post-response one', script('prerequest', 'postman.setNextRequest(undefined);'), script('test', "postman.setNextRequest('C');")),
  {
    name: 'the collection script sets null, the request script passes undefined',
    collection: {
      event: [script('test', 'pm.execution.setNextRequest(null);')],
      item: [{ name: 'A', event: [script('test', 'pm.execution.setNextRequest(undefined);')], request: '__BASE__/a' }, { name: 'B', request: '__BASE__/b' }],
    },
  },
  flow('only undefined', script('test', 'postman.setNextRequest(undefined);')),
  flow('when the later script calls nothing the earlier call stands', script('prerequest', "postman.setNextRequest('C');"), script('test', 'pm.test("a", () => {});')),
];
