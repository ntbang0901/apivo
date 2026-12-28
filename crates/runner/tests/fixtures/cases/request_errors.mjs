// Requests that build but fail to send: the error code, and the test script still runs and can still change the next request.
import { script } from '../helpers.mjs';

const after = script('test', "console.log('đã chạy test', typeof pm.response?.code); pm.test('luôn đạt', () => {}); pm.test('có response', () => pm.response.to.have.status(200)); pm.environment.set('done', 1); pm.execution.setNextRequest('cuối');");
const flow = (name, request) => ({
  name,
  environment: { base: '__BASE__' },
  collection: { item: [{ name: 'hỏng', event: [after], request }, { name: 'bị bỏ qua', request: '{{base}}/bo-qua' }, { name: 'cuối', request: '{{base}}/cuoi' }] },
});
const get = (url, ...header) => ({ method: 'GET', url, header });

export default [
  flow('cannot connect', get('http://127.0.0.1:1/x')),
  flow('header name with spaces', get('{{base}}/x', { key: 'a b', value: '1' })),
  flow('header name with Vietnamese characters', get('{{base}}/x', { key: 'tên', value: '1' })),
  flow('header value with a newline', get('{{base}}/x', { key: 'a', value: '1\n2' })),
  flow('method with a space in the middle', { method: 'A B', url: '{{base}}/x' }),
  flow('method with Vietnamese characters', { method: 'GỬI', url: '{{base}}/x' }),
];
