// Requests that cannot be built so are never sent: the test script must still run as for a failed send.
import { script } from '../helpers.mjs';

const after = script('test', "console.log('đã chạy test', typeof pm.response?.code); pm.test('luôn đạt', () => {}); pm.test('có response', () => pm.response.to.have.status(200)); pm.environment.set('done', 1); pm.execution.setNextRequest('cuối');");
// Reporting at once instead of trying to connect is deliberate, so only the error code follows s1post. The script part follows the reference.
const flow = (name, url, reason) => ({
  name,
  why: 's1post reports the error while building the URL, before connecting',
  ours: ({ networkErrors }) => { networkErrors[0].code = reason; },
  environment: { base: '__BASE__' },
  collection: { item: [{ name: 'hỏng', event: [after], request: { method: 'GET', url } }, { name: 'bị bỏ qua', request: '{{base}}/bo-qua' }, { name: 'cuối', request: '{{base}}/cuoi' }] },
});

export default [
  flow('host holding {{variable}}: the test script still runs', '{{chua_khai_bao}}/x', 'invalid URL: the host name uses a variable with no value: {{chua_khai_bao}}'),
  flow('empty URL: the test script still runs', '', 'the URL is empty'),
];
