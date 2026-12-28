// pm.execution.runRequest: which scripts and variables the sub-request runs with, and what it leaves for the caller.
import { script } from '../helpers.mjs';

const get = (name, events = {}, url = `__BASE__/${name}`) => ({ name, event: Object.entries(events).map(([listen, code]) => script(listen, ...[code].flat())), request: url });
const all = (name, item, rest = {}) => ({ name, newman: 'Newman 6.2.3 does not have runRequest yet', collection: { item, ...rest } });
const call = "try { const r = await pm.execution.runRequest('con'); console.log(r === null ? 'null' : r.code); } catch (error) { console.log('lỗi', error.name, error.code); }";
/** Calls request `con` then stops, so it does not run again in normal order. */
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
  all('called twice in a test script', [
    get('cha', {
      test: ["for (const user of ['mot', 'hai']) { const r = await pm.execution.runRequest('login', { variables: { user } }); console.log(r.code, pm.environment.get('token')); }", "pm.test('của cha', () => {}); pm.execution.setNextRequest(null);"],
    }),
    login,
  ]),
  all('without await', [parent("pm.execution.runRequest('con').then((r) => console.log('xong', r.code)); console.log('trước');"), get('con', { test: "pm.environment.set('x', 1);" })]),
  all('collection and folder scripts around the sub-request run too; setNextRequest there has no effect', [
    parent(),
    { name: 'F', event: [script('prerequest', "console.log('folder', pm.info.requestName);")], item: [get('con', { prerequest: "console.log('con');", test: "pm.execution.setNextRequest('khac');" })] },
    get('khac'),
  ], { event: [script('prerequest', "console.log('collection', pm.info.requestName);"), script('test', "console.log('collection sau', pm.info.requestName);")] }),
  all('two levels of nesting', [
    get('cha', { prerequest: "await pm.execution.runRequest('giua'); console.log(pm.environment.get('x'));", test: 'pm.execution.setNextRequest(null);' }),
    get('giua', { prerequest: "await pm.execution.runRequest('trong'); pm.environment.set('x', pm.environment.get('x') + ' giữa');" }),
    get('trong', { test: "pm.environment.set('x', 'trong');" }),
  ]),
  all('the sub-request shares undeclared globals with the waiting script', [
    get('cha', { prerequest: "shared = ['cha']; note = (text) => { shared.push(text); pm.test('do hàm của cha: ' + text, () => {}); }; await pm.execution.runRequest('con'); console.log(shared.join(), fromChild); note('sau');", test: 'console.log(shared.join()); pm.execution.setNextRequest(null);' }),
    get('con', { prerequest: "note('con'); fromChild = pm.info.requestName;", test: "setTimeout(() => note('timer con'), 5);" }),
  ]),
  all('functions of the waiting script can set timers and send requests for the sub-request\'s script', [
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
  all('the sub-request calls skipRequest', [parent(), get('con', { prerequest: 'pm.execution.skipRequest();' })]),
  all('the sub-request\'s test fails and its script errors', [parent(), get('con', { test: "pm.test('của con', () => pm.expect(1).to.equal(2)); throw new Error('hỏng sau');" })]),
  all('no request to call', [parent("try { const r = await pm.execution.runRequest('khong-co'); console.log(r); } catch (error) { console.log('lỗi', error.name); }")]),
];
