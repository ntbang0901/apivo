// Cookies across requests: redirects, host changes, iterations, typed cookies, scripts.
import { script } from '../helpers.mjs';

const show = script('test', 'console.log(pm.info.requestName, pm.response.code, pm.cookies.toObject());');
const set = (values, more) => ({ headers: values.map((value) => ['Set-Cookie', value]), body: 'xong', ...more });
const to = (path, values, status = 302) => ({ status, headers: [['Location', path], ...values.map((value) => ['Set-Cookie', value])] });
const done = { body: 'xong' };
const send = (path, own, settings) => ({
  name: path,
  request: { method: 'GET', url: `__BASE__${path}`, ...own },
  ...(settings && { protocolProfileBehavior: settings }),
});
const typed = (...values) => ({ header: values.map(([key, value]) => ({ key, value })) });

const local = script('prerequest', "pm.variables.set('local', '__BASE__'.replace('127.0.0.1', 'localhost'));");
const jar = { '/a': set(['a=1; Path=/', 'b=2; Path=/']), '/b': done, '/c': done, '/d': done, '/e': done };

export default [
  {
    name: 'a cookie set on a 302 is sent on the next hop, and later hops override it',
    replies: {
      '/login': to('/home', ['sid=1; Path=/; HttpOnly', 'rieng=1; Path=/login']),
      '/home': to('/cuoi', ['sid=2; Path=/', 'home=1; Path=/'], 301),
      '/cuoi': set(['cuoi=1; Path=/']),
      '/sau': done,
    },
    collection: { event: [show], item: [send('/login', { method: 'POST', body: { mode: 'raw', raw: 'x' } }), send('/sau')] },
  },
  {
    name: 'one jar per host, also when redirecting between hosts',
    replies: { '/a': set(['a=1; Path=/']), '/x': to('__BASE__/b', ['x=1; Path=/']), '/b': set(['b=1; Path=/']), '/c': done },
    collection: {
      event: [local, show],
      item: [send('/a'), { name: 'local x', request: '{{local}}/x' }, { name: 'local c', request: '{{local}}/c' }, send('/c')],
    },
  },
  {
    name: 'several Cookie headers spelled alike are merged',
    replies: jar,
    collection: {
      event: [show],
      item: [send('/b', typed(['Cookie', 'x=1'], ['Cookie', 'y=2'])), send('/a'), send('/c', typed(['Cookie', 'x=1'], ['Cookie', 'y=2']))],
    },
  },
  {
    name: 'a typed Cookie survives redirects within one host',
    replies: { '/a': jar['/a'], '/r': to('/b', ['moi=1; Path=/', 'go=doi; Path=/']), '/b': done },
    collection: { event: [show], item: [send('/a'), send('/r', typed(['Cookie', 'x=tay']))] },
  },
  {
    name: 'disableCookies: neither send nor store, redirects included',
    replies: { '/a': [set(['a=1; Path=/']), set(['a=2; Path=/'])], '/r': to('/b', ['moi=1; Path=/']), '/b': done, '/c': done },
    collection: {
      event: [show],
      item: [
        send('/a'),
        send('/a', {}, { disableCookies: true }),
        send('/r', {}, { disableCookies: true }),
        send('/c', typed(['Cookie', 'x=tay']), { disableCookies: true }),
        send('/c'),
      ],
    },
  },
];
