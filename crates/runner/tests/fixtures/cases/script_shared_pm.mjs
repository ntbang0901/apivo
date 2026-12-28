// Functions left by an earlier script still hold its `pm`: which parts still work, which do not. And what is reset
// at the start of each script.
import { script } from '../helpers.mjs';

const get = (name, events) => ({
  name,
  event: Object.entries(events).map(([listen, code]) => script(listen, ...[code].flat())),
  request: `__BASE__/${name}`,
});
const flow = (name, ...item) => ({ name, environment: { old: 1 }, globals: { old: 1 }, collection: { item } });

export default [
  flow(
    'setting variables and choosing the next request through an old pm has no effect',
    get('a', { prerequest: "save = (value) => { pm.environment.set('late', value); pm.globals.unset('old'); pm.variables.set('mine', value); pm.execution.setNextRequest(null); return pm.environment.get('late'); };" }),
    get('b', { test: "console.log(save(2)); console.log(pm.environment.has('late'), pm.globals.has('old'), pm.variables.has('mine'));" }),
    get('c', {}),
  ),
  flow(
    'skipping through an old pm does nothing',
    get('a', { prerequest: "skip = () => { pm.execution.skipRequest(); return 'chạy tiếp'; };" }),
    get('b', { prerequest: "console.log(skip());" }),
  ),
  {
    ...flow(
      'timers and requests inside an earlier script\'s function belong to the running script',
      get('a', { prerequest: "sleep = (ms) => new Promise((done) => setTimeout(done, ms)); send = (then) => pm.sendRequest('__BASE__/x', then);" }),
      get('b', { prerequest: "sleep(1).then(() => { console.log('đã ngủ'); send((error, response) => console.log('trả lời', response.code)); });" }),
    ),
    why: 'shared functions such as sleep must work in later scripts. In Postman their Promise silently never resolves',
    ours: ({ console, requests }) => {
      console.push(['log', 'đã ngủ'], ['log', 'trả lời', 200]);
      const [, b] = requests;
      requests.splice(1, 0, { ...b, line: 'GET /x HTTP/1.1' });
    },
  },
  {
    ...flow(
      'an old timer id does not clear a later script\'s timer',
      get('a', { prerequest: "old = setInterval(() => {}, 1); clearInterval(old);" }),
      get('b', { prerequest: "const mine = setInterval(() => { console.log('còn'); clearInterval(mine); }, 5); clearInterval(old);" }),
    ),
    why: 'Postman restarts ids per script, so clearInterval(old) clears an unrelated timer',
    ours: ({ console }) => console.push(['log', 'còn']),
  },
  flow(
    'an old console and pm.test write to the running script',
    get('a', { prerequest: "report = (text) => { console.log(text); pm.test('kiểm ' + text, () => { throw new Error(text); }); pm.test.skip('bỏ ' + text); };" }),
    get('b', { test: "pm.test('trước', () => {}); report('từ a'); pm.test('sau', () => {});" }),
  ),
  flow(
    'an earlier request\'s response is still readable',
    get('a', { test: "last = pm.response; read = () => pm.response.json().path;" }),
    get('b', { test: "console.log(last.json().path, read(), pm.response.json().path, last === pm.response);" }),
  ),
  {
    ...flow(
      'a script overriding a built-in name: the next one gets the original back, own variables stay',
      get('a', { prerequest: ["JSON = 1; Math = 2; Promise = 3; setTimeout = 4; Buffer = 5; URL = 6; pm = 7; postman = 8; tests = 9; _ = 10; moment = 11;", "delete globalThisIsNot; gone = 1; delete gone; later = 1;"] }),
      get('b', { prerequest: "console.log([JSON, Math, Promise, setTimeout, Buffer, URL, pm, postman, tests, _].map((it) => typeof it).join(), moment, typeof gone, later);" }),
    ),
    newman: 'Newman 6.2.3 has no built-in URL so keeps the assigned value',
  },
  {
    ...flow(
      'variables assigned before a script fails or skips remain',
      get('a', { prerequest: "first = 1; throw new Error('hỏng');" }),
      get('b', { prerequest: "second = 2; pm.execution.skipRequest();" }),
      get('c', { prerequest: "console.log(first, second);" }),
    ),
    newman: 'Newman 6.2.3 loses variables assigned before the script failed',
  },
  flow(
    'top-level this is not where globals live',
    get('a', { prerequest: "this.mine = 1; console.log(typeof mine, typeof this.pm, typeof this.JSON); (function () { this.shared = 2; })(); console.log(shared);" }),
    get('b', { prerequest: "console.log(typeof this.mine, shared);" }),
  ),
  flow(
    'an error in an earlier script\'s function names the right function',
    get('a', { prerequest: ["// hàm dùng chung", "broken = (data) => { const chữ = 'có dấu'; return data.itemz.map((it) => it); };", "wrong = (data) => { const chữ = 'có dấu'; return data.countx(); };"] }),
    get('b', { test: ["pm.test('thuộc tính', () => broken({}));", "pm.test('hàm', () => wrong({}));"] }),
  ),
];
