// Errors after the script body finished: in timers, callbacks, unhandled Promises.
import { script } from '../helpers.mjs';

const one = (name, listen, code) => ({
  name,
  environment: { base: '__BASE__' },
  collection: {
    item: [
      { name: 'a', event: [script(listen, "pm.test('trước', () => {});", ...[code].flat()), script('test', "pm.test('script sau', () => {});")], request: '{{base}}/a?t={{token}}' },
      { name: 'b', request: '{{base}}/b' },
    ],
  },
});
const refused = 'http://127.0.0.1:1/';

export default [
  one('an error thrown in setTimeout; other timers still run', 'prerequest', ["setTimeout(() => { throw new Error('trong timer'); }, 1);", "setTimeout(() => pm.environment.set('token', 'timer sau'), 15);"]),
  one('an error thrown in a pm.sendRequest callback', 'prerequest', "pm.sendRequest(pm.environment.get('base') + '/x', (error, response) => { pm.environment.set('token', 'đã đặt'); throw new RangeError('trong callback'); });"),
  {
    ...one('the callback reads the response during a network failure', 'prerequest', `pm.sendRequest('${refused}', (error, response) => { if (!response) throw new Error('không có response: ' + error.code); });`),
    newman: 'Newman 6.2.3 does not report errors thrown in callbacks on network failures',
  },
  {
    ...one('an unhandled rejected Promise', 'test', ["Promise.reject(new Error('không ai bắt'));", "pm.test('vẫn chạy tiếp', () => {});"]),
    newman: 'Newman 6.2.3 exits as soon as a Promise is rejected',
  },
  {
    ...one('an unawaited async function fails', 'test', "(async () => { await null; khong_co(); })();"),
    newman: 'Newman 6.2.3 exits as soon as a Promise is rejected',
  },
  {
    ...one('a failing top-level await stops what follows', 'test', ["await Promise.reject(new TypeError('khi chờ'));", "pm.test('không tới đây', () => {});"]),
    newman: 'Newman 6.2.3 does not allow top-level await in scripts',
  },
  one('a caught late error does not count', 'test', ["Promise.reject(new Error('đã bắt')).catch((error) => console.log(error.message));", "setTimeout(() => { try { null.x; } catch { console.log('đã bắt trong timer'); } }, 1);"]),
];
