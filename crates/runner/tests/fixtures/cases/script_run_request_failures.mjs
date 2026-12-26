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
  {
    ...all('biến đưa vào chỉ request con thấy, biến request con lưu thì request cha dùng được', [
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
    why: 'pm.variables.set là biến của riêng một request; ở Postman biến request con đặt lọt sang request đã gọi nó',
    ours: ({ requests, console }) => {
      requests[1].line = requests[1].line.replace('own=con', 'own={{own}}');
      console[1][6] = false;
    },
    warnings: ['biến chưa khai báo: own'],
  },
  {
    ...all('request con nhận xác thực của collection và đặt được cookie', [parent("const r = await pm.execution.runRequest('con'); console.log(r.code);"), get('con')], {
      auth: { type: 'bearer', bearer: [{ key: 'token', value: 'chung' }] },
    }),
    replies: { '/con': { headers: [['Set-Cookie', 'sid=1; Path=/']], body: 'xong' } },
    why: 'Ở postman-runtime, cookie của request con không tới request đã gọi nó, nên gọi request đăng nhập bằng runRequest không có tác dụng',
    ours: ({ requests }) => { requests[1].headers.push(['Cookie', 'sid=1']); },
  },
  {
    ...all('script trước của request con lỗi', [parent(), get('con', { prerequest: "throw new Error('hỏng trước');", test: "pm.test('của con', () => {});" })]),
    warnings: ['script chạy trước đã hỏng nên request không được gửi'],
  },
  all('request con không nối được', [parent(), get('con', { test: "console.log('script sau của con');" }, 'http://127.0.0.1:1/con')]),
];
