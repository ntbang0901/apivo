// pm.cookies and pm.cookies.jar() across requests: what is seen, changed and sent next.
import { script } from '../helpers.mjs';

const get = (name, ...event) => ({ name, event, request: `{{base}}/${name}` });
const before = (...lines) => script('prerequest', "const jar = pm.cookies.jar(), url = pm.environment.get('base');", ...lines);
const after = (...lines) => script('test', ...lines);
const show = 'console.log(pm.info.requestName, pm.info.eventName, pm.cookies.toObject(), pm.cookies.count());';
const set = (...values) => ({ headers: values.map((value) => ['Set-Cookie', value]), body: '' });
const environment = { base: '__BASE__' };

export default [
  {
    name: 'server cookies by path, deleted with Max-Age and Expires',
    environment,
    collection: {
      event: [script('prerequest', show), after(show)],
      item: [get('login'), get('b'), get('admin/x'), get('logout'), get('b')],
    },
    replies: {
      '/login': set('sid=1; Path=/; HttpOnly', 'adm=2; Path=/admin', 'ten=%C4%91%E1%BB%95i%20t%C3%AAn; Path=/', 'q="nhay"; Path=/'),
      '/logout': set('sid=; Path=/; Max-Age=0', 'ten=x; Path=/; Expires=Thu, 01 Jan 1970 00:00:00 GMT'),
    },
  },
  {
    name: 'get, has, one and response.cookies of the just sent request',
    environment,
    collection: {
      item: [
        get(
          'login',
          after(
            "console.log(pm.cookies.get('sid'), pm.cookies.has('sid'), pm.cookies.get('SID'), pm.cookies.get('ten'), pm.cookies.has('khong'), pm.cookies.get('khong'));",
            "const cookie = pm.cookies.one('sid'); console.log(cookie.name, cookie.value, cookie.domain, cookie.path, cookie.httpOnly, cookie.secure, cookie.hostOnly);",
            "console.log(pm.response.cookies.count(), pm.response.headers.filter(({ key }) => key === 'Set-Cookie').length, postman.getResponseCookie('sid').value);",
            "pm.test('sid', () => pm.expect(pm.cookies.get('sid')).to.equal('1'));",
          ),
        ),
      ],
    },
    replies: { '/login': set('sid=1; Path=/; HttpOnly', 'ten=a%20b') },
  },
  {
    name: 'jar set, get, getAll, unset, clear with callbacks: the next request sees it at once',
    environment,
    collection: {
      item: [
        get(
          'a',
          before(
            "jar.set(url, 'a', '1', (error, cookie) => {",
            '  console.log(error, cookie.name, cookie.value);',
            "  jar.set(url, 'b', '2', () => jar.get(url, 'a', (error, value) => {",
            '    console.log(error, value);',
            "    jar.getAll(url, (error, all) => console.log(error, all.map((cookie) => cookie.name + '=' + cookie.value).join()));",
            '  }));',
            '});',
          ),
          after(show),
        ),
        get('b', before("jar.unset(url, 'a', (error) => { console.log(error); jar.get(url, 'a', (error, value) => console.log(error, value)); });")),
        get('c', before('jar.clear(url, (error) => { console.log(error); jar.getAll(url, (error, all) => console.log(all.length)); });')),
      ],
    },
  },
  {
    name: 'jar.set takes objects and strings, by path; other hosts\' cookies stay apart',
    environment,
    collection: {
      item: [
        get(
          'a',
          before(
            "const wanted = [[url, { name: 'o', value: 'x y', path: '/a', httpOnly: true }], [url, 'chuoi=1; Path=/'], [url + '/sau/nua', 'sau', 'z'], ['http://khac.test/', 'khac', '1']];",
            'const next = () => {',
            '  if (wanted.length) return jar.set(...wanted.shift(), next);',
            "  jar.getAll(url, (error, all) => jar.getAll(url + '/a', (error, inner) => console.log(all.length, inner.length)));",
            "  jar.get('http://khac.test/', 'khac', (error, value) => console.log(value));",
            "  jar.get(url, 'khong', (error, value) => console.log(error, value));",
            '};',
            'next();',
          ),
        ),
        get('b'),
        get('sau/d'),
      ],
    },
  },
  {
    name: 'the jar works with await',
    newman: 'Newman 6.2.3 does not allow top-level await in scripts',
    environment,
    collection: {
      item: [
        get('a', before("await jar.set(url, 'a', '1'); console.log(await jar.get(url, 'a'), (await jar.getAll(url)).length); await jar.unset(url, 'a'); console.log(await jar.get(url, 'a'));")),
        get('b', before('await jar.clear(url); console.log((await jar.getAll(url)).length);')),
      ],
    },
  },
  {
    name: 'a Cookie header added by a script is joined with jar cookies',
    environment,
    collection: {
      item: [
        get('login'),
        get('b', before("pm.request.headers.add({ key: 'Cookie', value: 'tay=1' });"), after("console.log(pm.request.headers.get('Cookie'));")),
        get('c', before("pm.sendRequest({ url: url + '/s', header: { Cookie: 'rieng=2' } });")),
      ],
    },
    replies: { '/login': set('sid=1; Path=/') },
  },
  {
    name: 'cookies survive iterations, and pm.sendRequest cookies serve the main request',
    environment,
    iterations: 2,
    collection: {
      item: [
        get('a', before(show, "if (!pm.info.iteration) pm.sendRequest(url + '/login', (error, response, { cookies }) => console.log(cookies.get('sid')));")),
        get('b', before(show)),
      ],
    },
    replies: { '/login': set('sid=1; Path=/') },
  },
];
