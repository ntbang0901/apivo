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
  {
    ...all('variables passed in are seen only by the sub-request; variables it saves are usable by the parent', [
      get(
        'cha',
        {
          prerequest: [
            "pm.variables.set('temporary', 'cua-cha');",
            "const r = await pm.execution.runRequest('login', { variables: { user: 'hoa' } });",
            "console.log(r.code, r.json().target, pm.environment.get('token'), pm.globals.get('g'), pm.variables.has('user'), pm.variables.has('own'), pm.variables.get('temporary'));",
          ],
          test: "pm.test('của cha', () => {}); pm.execution.setNextRequest(null);",
        },
        '__BASE__/cha?t={{token}}&own={{own}}',
      ),
      login,
    ]),
    why: 'pm.variables.set is private to one request; in Postman a sub-request\'s variable leaks to its caller',
    ours: ({ requests, console }) => {
      requests[1].line = requests[1].line.replace('own=con', 'own={{own}}');
      console[1][6] = false;
    },
    warnings: ['undeclared variables: own'],
  },
  {
    ...all('the sub-request gets collection auth and can set cookies', [parent("const r = await pm.execution.runRequest('con'); console.log(r.code);"), get('con')], {
      auth: { type: 'bearer', bearer: [{ key: 'token', value: 'chung' }] },
    }),
    replies: { '/con': { headers: [['Set-Cookie', 'sid=1; Path=/']], body: 'xong' } },
    why: 'In postman-runtime a sub-request\'s cookies do not reach the caller, so calling a login request with runRequest has no effect',
    ours: ({ requests }) => { requests[1].headers.push(['Cookie', 'sid=1']); },
  },
  {
    ...all('the sub-request\'s pre-request script fails', [parent(), get('con', { prerequest: "throw new Error('hỏng trước');", test: "pm.test('của con', () => {});" })]),
    warnings: ['the pre-request script failed, so the request was not sent'],
  },
  all('the sub-request cannot connect', [parent(), get('con', { test: "console.log('script sau của con');" }, 'http://127.0.0.1:1/con')]),
];
