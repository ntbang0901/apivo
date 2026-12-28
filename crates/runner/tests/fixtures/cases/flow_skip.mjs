// pm.execution.skipRequest: what is skipped and what still runs.
import { script } from '../helpers.mjs';

const get = (name, ...event) => ({ name, event, request: { method: 'GET', url: `__BASE__/${encodeURIComponent(name)}` } });
const before = (...lines) => script('prerequest', ...lines);
const after = (...lines) => script('test', ...lines);
const folder = (name, item, ...event) => ({ name, item, event });
const skip = 'pm.execution.skipRequest();';

export default [
  {
    name: 'skip the request and post-response scripts, keep variables and tests, go to the next request',
    collection: {
      event: [after("console.log('sau', pm.info.requestName);")],
      item: [
        get('A', before("pm.environment.set('x', 1); pm.test('đã chạy', () => {}); pm.execution.skipRequest(); pm.environment.set('x', 2); console.log('sau lời gọi');"), after("pm.test('không chạy', () => {});")),
        get('B', after("pm.test('x', () => pm.expect(pm.environment.get('x')).to.equal(1));")),
      ],
    },
  },
  {
    name: 'when the collection skips a request by name, folder and request scripts do not run',
    collection: {
      event: [before("console.log('collection'); if (pm.info.requestName === 'A') pm.execution.skipRequest();"), before("console.log('collection, script thứ hai');")],
      item: [folder('F', [get('A', before("console.log('A');")), get('B', before("console.log('B');"))], before("console.log('F');"))],
    },
  },
  {
    name: 'a folder skips every request inside',
    collection: { item: [folder('F', [get('A'), folder('G', [get('B')])], before(skip)), get('C')] },
  },
  {
    name: 'a jump set before skipping still applies',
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
    name: 'a jump set after skipping does not apply',
    collection: { item: [get('A', before(skip, "pm.execution.setNextRequest('C');")), get('B'), get('C')] },
  },
  {
    name: 'jump in a parent script, skip in a child script',
    collection: { event: [before("if (pm.info.requestName === 'A') pm.execution.setNextRequest('C');")], item: [get('A', before(skip)), get('B'), get('C')] },
  },
  {
    name: 'skip based on each iteration\'s data',
    data: [{ bỏ: true }, { bỏ: false }, { bỏ: 1 }],
    collection: { item: [get('A', before("if (pm.iterationData.get('bỏ')) pm.execution.skipRequest();")), get('B')] },
  },
  {
    name: 'skip inside pm.test and inside setTimeout',
    collection: {
      item: [
        get('A', before("pm.test('t', () => { pm.execution.skipRequest(); }); console.log('A');")),
        get('B', before("setTimeout(() => { pm.execution.skipRequest(); console.log('trong hẹn giờ'); }, 5); console.log('B');")),
        get('C'),
      ],
    },
  },
  {
    name: 'a pm.sendRequest made before skipping is sent, but its callback does not run',
    replies: { '/log': { body: 'đã ghi', delay: 50 } },
    collection: { item: [get('A', before("pm.sendRequest('__BASE__/log', () => console.log('trả lời'));", skip)), get('B')] },
  },
  {
    name: 'calling it in a post-response script is a script error',
    collection: { item: [get('A', after("pm.execution.skipRequest(); console.log('còn chạy');")), get('B')] },
  },
  {
    name: 'a skipped request is not sent even with a bad URL, and is not a network error',
    collection: { item: [{ ...get('A', before(skip)), request: 'http://127.0.0.1:1/' }, get('B')] },
  },
];
