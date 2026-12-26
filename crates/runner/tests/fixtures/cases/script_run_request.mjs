// pm.execution.runRequest: request con chạy với script nào, biến nào, và để lại gì cho request đã gọi nó.
import { script } from '../helpers.mjs';

const get = (name, events = {}, url = `__BASE__/${name}`) => ({ name, event: Object.entries(events).map(([listen, code]) => script(listen, ...[code].flat())), request: url });
const all = (name, item, rest = {}) => ({ name, newman: 'Newman 6.2.3 chưa có runRequest', collection: { item, ...rest } });
const call = "try { const r = await pm.execution.runRequest('con'); console.log(r === null ? 'null' : r.code); } catch (error) { console.log('lỗi', error.name, error.code); }";
/** Gọi request `con` rồi dừng, để nó không chạy thêm lần nữa theo thứ tự thường. */
const parent = (code = call) => get('cha', { prerequest: code, test: "pm.test('của cha', () => {}); pm.execution.setNextRequest(null);" });
const login = get(
  'login',
  {
    prerequest: ["console.log(pm.info.requestName, pm.info.eventName, pm.variables.get('user'), pm.variables.get('temporary'));", "pm.variables.set('own', 'con');", "pm.globals.set('g', 'moi');"],
    test: ["pm.test('của con', () => pm.expect(pm.response.code).to.equal(200));", "pm.environment.set('token', 't-' + pm.variables.get('user'));"],
  },
  '__BASE__/login?u={{user}}',
);

export default [
  all('gọi hai lần trong script test', [
    get('cha', {
      test: ["for (const user of ['mot', 'hai']) { const r = await pm.execution.runRequest('login', { variables: { user } }); console.log(r.code, pm.environment.get('token')); }", "pm.test('của cha', () => {}); pm.execution.setNextRequest(null);"],
    }),
    login,
  ]),
  all('không await', [parent("pm.execution.runRequest('con').then((r) => console.log('xong', r.code)); console.log('trước');"), get('con', { test: "pm.environment.set('x', 1);" })]),
  all('script của collection và folder chứa request con cũng chạy, setNextRequest trong đó không có tác dụng', [
    parent(),
    { name: 'F', event: [script('prerequest', "console.log('folder', pm.info.requestName);")], item: [get('con', { prerequest: "console.log('con');", test: "pm.execution.setNextRequest('khac');" })] },
    get('khac'),
  ], { event: [script('prerequest', "console.log('collection', pm.info.requestName);"), script('test', "console.log('collection sau', pm.info.requestName);")] }),
  all('gọi lồng hai tầng', [
    get('cha', { prerequest: "await pm.execution.runRequest('giua'); console.log(pm.environment.get('x'));", test: 'pm.execution.setNextRequest(null);' }),
    get('giua', { prerequest: "await pm.execution.runRequest('trong'); pm.environment.set('x', pm.environment.get('x') + ' giữa');" }),
    get('trong', { test: "pm.environment.set('x', 'trong');" }),
  ]),
  all('request con dùng chung biến gán không khai báo với script đang chờ nó', [
    get('cha', { prerequest: "shared = ['cha']; note = (text) => { shared.push(text); pm.test('do hàm của cha: ' + text, () => {}); }; await pm.execution.runRequest('con'); console.log(shared.join(), fromChild); note('sau');", test: 'console.log(shared.join()); pm.execution.setNextRequest(null);' }),
    get('con', { prerequest: "note('con'); fromChild = pm.info.requestName;", test: "setTimeout(() => note('timer con'), 5);" }),
  ]),
  all('hàm của script đang chờ hẹn giờ và gửi request được cho script của request con', [
    get('cha', {
      prerequest: [
        "sleep = (ms) => new Promise((done) => setTimeout(done, ms)); ask = async (path) => (await pm.sendRequest('__BASE__/' + path)).code;",
        "call = async (name) => (await pm.execution.runRequest(name)).code; const timer = setTimeout(() => console.log('không được chạy'), 200); stop = () => clearTimeout(timer);",
        "await pm.execution.runRequest('con'); await sleep(1); console.log('cha', await ask('cua-cha'), pm.environment.get('x'), pm.environment.get('y'));",
      ],
      test: 'pm.execution.setNextRequest(null);',
    }),
    get('con', { prerequest: "stop(); pm.environment.set('y', 'con'); await sleep(1); console.log('con', await ask('cua-con')); console.log(await call('trong'));" }),
    get('trong', { prerequest: "await sleep(1); console.log('trong');", test: "pm.environment.set('x', 'trong');" }),
  ]),
  all('request con gọi skipRequest', [parent(), get('con', { prerequest: 'pm.execution.skipRequest();' })]),
  all('test của request con hỏng và script của nó lỗi', [parent(), get('con', { test: "pm.test('của con', () => pm.expect(1).to.equal(2)); throw new Error('hỏng sau');" })]),
  all('không có request cần gọi', [parent("try { const r = await pm.execution.runRequest('khong-co'); console.log(r); } catch (error) { console.log('lỗi', error.name); }")]),
];
