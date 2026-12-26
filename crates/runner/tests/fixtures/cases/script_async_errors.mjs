// Lỗi xảy ra sau khi thân script đã chạy xong: trong timer, trong callback, trong Promise không ai bắt.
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
  one('ném lỗi trong setTimeout, các timer khác vẫn chạy', 'prerequest', ["setTimeout(() => { throw new Error('trong timer'); }, 1);", "setTimeout(() => pm.environment.set('token', 'timer sau'), 15);"]),
  one('ném lỗi trong callback của pm.sendRequest', 'prerequest', "pm.sendRequest(pm.environment.get('base') + '/x', (error, response) => { pm.environment.set('token', 'đã đặt'); throw new RangeError('trong callback'); });"),
  {
    ...one('callback đọc response trong khi hỏng mạng', 'prerequest', `pm.sendRequest('${refused}', (error, response) => { if (!response) throw new Error('không có response: ' + error.code); });`),
    newman: 'Newman 6.2.3 không báo lỗi ném ra trong callback khi hỏng mạng',
  },
  {
    ...one('Promise bị từ chối mà không ai bắt', 'test', ["Promise.reject(new Error('không ai bắt'));", "pm.test('vẫn chạy tiếp', () => {});"]),
    newman: 'Newman 6.2.3 thoát ngay khi có Promise bị từ chối',
  },
  {
    ...one('hàm async không ai chờ bị lỗi', 'test', "(async () => { await null; khong_co(); })();"),
    newman: 'Newman 6.2.3 thoát ngay khi có Promise bị từ chối',
  },
  {
    ...one('await ở ngoài cùng bị lỗi thì phần sau không chạy', 'test', ["await Promise.reject(new TypeError('khi chờ'));", "pm.test('không tới đây', () => {});"]),
    newman: 'Newman 6.2.3 không cho await ở ngoài cùng của script',
  },
  one('lỗi muộn đã bắt thì không tính', 'test', ["Promise.reject(new Error('đã bắt')).catch((error) => console.log(error.message));", "setTimeout(() => { try { null.x; } catch { console.log('đã bắt trong timer'); } }, 1);"]),
];
