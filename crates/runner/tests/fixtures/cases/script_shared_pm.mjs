// Hàm do script trước để lại vẫn cầm `pm` của script đó: phần nào còn tác dụng, phần nào không. Và những gì bị đặt lại ở
// đầu mỗi script.
import { script } from '../helpers.mjs';

const get = (name, events) => ({
  name,
  event: Object.entries(events).map(([listen, code]) => script(listen, ...[code].flat())),
  request: `__BASE__/${name}`,
});
const flow = (name, ...item) => ({ name, environment: { old: 1 }, globals: { old: 1 }, collection: { item } });

export default [
  flow(
    'đặt biến và chọn request kế qua pm cũ thì không có tác dụng',
    get('a', { prerequest: "save = (value) => { pm.environment.set('late', value); pm.globals.unset('old'); pm.variables.set('mine', value); pm.execution.setNextRequest(null); return pm.environment.get('late'); };" }),
    get('b', { test: "console.log(save(2)); console.log(pm.environment.has('late'), pm.globals.has('old'), pm.variables.has('mine'));" }),
    get('c', {}),
  ),
  flow(
    'bỏ qua request, hẹn giờ và gửi request qua pm cũ thì không có gì xảy ra',
    get('a', { prerequest: "skip = () => { pm.execution.skipRequest(); return 'chạy tiếp'; }; later = () => setTimeout(() => console.log('timer'), 1); send = () => pm.sendRequest('__BASE__/x', () => console.log('trả lời'));" }),
    get('b', { prerequest: "console.log(skip()); later(); send(); setTimeout(() => console.log('timer của b'), 20);" }),
  ),
  flow(
    'console và pm.test cũ thì ghi cho script đang chạy',
    get('a', { prerequest: "report = (text) => { console.log(text); pm.test('kiểm ' + text, () => { throw new Error(text); }); pm.test.skip('bỏ ' + text); };" }),
    get('b', { test: "pm.test('trước', () => {}); report('từ a'); pm.test('sau', () => {});" }),
  ),
  flow(
    'response của request trước vẫn đọc được',
    get('a', { test: "last = pm.response; read = () => pm.response.json().path;" }),
    get('b', { test: "console.log(last.json().path, read(), pm.response.json().path, last === pm.response);" }),
  ),
  {
    ...flow(
      'gán đè tên có sẵn thì script sau nhận lại bản gốc, biến tự đặt thì còn',
      get('a', { prerequest: ["JSON = 1; Math = 2; Promise = 3; setTimeout = 4; Buffer = 5; URL = 6; pm = 7; postman = 8; tests = 9; _ = 10; moment = 11;", "delete globalThisIsNot; gone = 1; delete gone; later = 1;"] }),
      get('b', { prerequest: "console.log([JSON, Math, Promise, setTimeout, Buffer, URL, pm, postman, tests, _].map((it) => typeof it).join(), moment, typeof gone, later);" }),
    ),
    newman: 'Newman 6.2.3 không có sẵn URL nên giữ lại giá trị đã gán',
  },
  {
    ...flow(
      'biến gán trước khi script lỗi hay bị bỏ qua vẫn còn',
      get('a', { prerequest: "first = 1; throw new Error('hỏng');" }),
      get('b', { prerequest: "second = 2; pm.execution.skipRequest();" }),
      get('c', { prerequest: "console.log(first, second);" }),
    ),
    newman: 'Newman 6.2.3 làm mất biến gán trước khi script lỗi',
  },
  flow(
    'this ở ngoài cùng không phải là nơi chứa biến toàn cục',
    get('a', { prerequest: "this.mine = 1; console.log(typeof mine, typeof this.pm, typeof this.JSON); (function () { this.shared = 2; })(); console.log(shared);" }),
    get('b', { prerequest: "console.log(typeof this.mine, shared);" }),
  ),
  flow(
    'lỗi trong hàm của script trước chỉ đúng tên hàm',
    get('a', { prerequest: ["// hàm dùng chung", "broken = (data) => { const chữ = 'có dấu'; return data.itemz.map((it) => it); };", "wrong = (data) => { const chữ = 'có dấu'; return data.countx(); };"] }),
    get('b', { test: ["pm.test('thuộc tính', () => broken({}));", "pm.test('hàm', () => wrong({}));"] }),
  ),
];
