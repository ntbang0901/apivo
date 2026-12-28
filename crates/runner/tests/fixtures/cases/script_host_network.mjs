// What scripts ask the outside to do: cookies, pm.sendRequest, editing the request, reading back the sent one.
import { script } from '../helpers.mjs';
const json = (body, headers = []) => ({ headers: [['Content-Type', 'application/json'], ...headers], body });
const one = (name, listen, exec, { items = [], request = '__BASE__/a', ...rest } = {}) => ({ name, ...rest, collection: { ...(rest.auth && { auth: rest.auth }), item: [{ name: 'A', event: [script(listen, ...[exec].flat())], request }, ...items] } });
const B = { name: 'B', request: '__BASE__/b' };

export default [
  one('cookie: read after the response', 'test', "console.log(pm.cookies.get('sid'), pm.cookies.has('sid'), pm.cookies.toObject()); const jar = pm.cookies.jar(); jar.get('__BASE__/', 'sid', (e, v) => console.log(e, v)); jar.getAll('__BASE__/', (e, list) => console.log(e, list.map((c) => c.name + '=' + c.value), list.count()));", { replies: { '/a': json({}, [['Set-Cookie', 'sid=abc%20d; Path=/'], ['Set-Cookie', 'x="q v"; Path=/']]) }, items: [B] }),
  one('cookie: values with semicolons', 'prerequest', "pm.cookies.jar().set('__BASE__/', 'h', 'a;b', () => {});", { items: [B] }),
  {
    ...one('cookie: the text of a just set cookie', 'prerequest', "const jar = pm.cookies.jar(); const set = (...a) => new Promise((r) => jar.set('__BASE__/', ...a, (e, c) => { console.log(e && e.message, c && c.toString()); r(); })); await set({ name: 'o', value: 'v1', path: '/', httpOnly: true }); await set({ name: 'p', value: 'v2', expires: new Date(Date.UTC(2090, 0, 1)) }); await set({ name: 'm', value: 'v3', maxAge: 100 }); await set('raw=1; Path=/a; HttpOnly');", { items: [B] }),
    newman: 'Newman 6.2.3 does not allow top-level await in scripts',
  },
  {
    ...one('cookie: values with special characters', 'prerequest', "const jar = pm.cookies.jar(); const set = (n, v) => new Promise((r) => jar.set('__BASE__/', n, v, (e, c) => { console.log(n, e && e.message, c && c.value); r(); })); await set('a', 'x y'); await set('b', 'x=y'); await set('c', '\"q\"'); await set('e', ''); await set('f', 'a,b'); await set('g', 'a%3Bb'); await new Promise((r) => jar.getAll('__BASE__/', (e, l) => { console.log(l.map((c) => c.name + '=' + c.value)); r(); }));", { items: [B] }),
    why: 'Postman treats an empty-valued cookie as a nameless value: jar.set(url, "e", "") sends e, not e=',
    ours: ({ requests, console }) => {
      for (const { headers } of requests) headers[5][1] = headers[5][1].replace('; e;', '; e=;');
      console[3][3] = '';
      console[6][1][3] = 'e=';
    },
    newman: 'Newman 6.2.3 does not allow top-level await in scripts',
  },
  one('sendRequest: URL string with variables', 'prerequest', "pm.sendRequest('{{base}}/x?a={{v}}', (e, r) => { console.log(e && e.code, r && r.code); pm.sendRequest(pm.variables.replaceIn('{{base}}/y?a={{v}}'), (e2, r2) => console.log(e2, r2 && r2.code)); });", { environment: { base: '__BASE__', v: 'đ&1' } }),
  {
    ...one('sendRequest: variables inside objects', 'prerequest', "pm.sendRequest({ url: '{{base}}/x', method: 'POST', header: { 'X-V': '{{v}}' }, body: { mode: 'raw', raw: '{\"v\":\"{{v}}\"}' } }, (e, r) => console.log(e && e.message, r && r.json().body));", { environment: { base: '__BASE__', v: 'giá trị' } }),
    newman: 'Newman 6.2.3 still gives the callback an empty response on a network failure',
  },
  {
    ...one('sendRequest: network failure', 'prerequest', "pm.sendRequest('http://127.0.0.1:1/', (e2, r2) => { console.log(e2.name, e2.message, e2.code, e2.errno < 0, e2.syscall, r2, Object.keys(e2).sort().join()); pm.sendRequest('http://khong-co.invalid/', (e3, r3) => { console.log(e3.code, e3.syscall, e3.hostname, r3); }); });"),
    newman: 'Newman 6.2.3 network errors have no name or message',
  },
  {
    ...one('sendRequest: promise and await', 'prerequest', "try { const r = await pm.sendRequest('__BASE__/1'); console.log(r.code); await pm.sendRequest('http://127.0.0.1:1/'); } catch (e) { console.log(e.name, e.code, e.message); }"),
    newman: 'Newman 6.2.3 does not allow top-level await in scripts',
  },
  one('pm.request after sending', 'test', "console.log(pm.request.method, pm.request.url.toString(), pm.request.headers.has('User-Agent'), pm.request.headers.get('X-V'), pm.request.body && pm.request.body.raw, request.headers['X-V'], request.data, request.url, request.method, request.name);", { environment: { v: 'val 1&2' }, request: { method: 'POST', url: '__BASE__/a b?x={{v}}&y=c d', header: [{ key: 'X-V', value: '{{v}}' }], body: { mode: 'raw', raw: '{{v}}' } } }),
];
