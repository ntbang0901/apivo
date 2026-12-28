// Set-Cookie: which cookies are kept, which paths get them back, in which order.
import { script } from '../helpers.mjs';

const show = script('test', 'console.log(pm.info.requestName, pm.cookies.toObject());');
const set = (...values) => ({ headers: values.map((value) => ['Set-Cookie', value]), body: 'xong' });
const get = (path) => ({ name: path, request: `__BASE__${path}` });
/** /dat/x/y sets cookies; the following paths show which are sent back. */
const one = (name, values, paths = ['/dat/x/z'], more = {}) => ({
  name,
  replies: { '/dat/x/y': set(...values), ...Object.fromEntries(paths.map((path) => [path, { body: 'xong' }])) },
  collection: { event: [show], item: ['/dat/x/y', ...paths].map(get) },
  ...more,
});

export default [
  one('values with quotes, equals, commas, spaces, JSON', [
    'a=1',
    'b="co nhay"',
    'c=x=y=z',
    ' d = cach ',
    'e=1,2',
    'f=%20%C4%91',
    'g={"a":1}',
    'h=" "',
    'i=a b',
  ]),
  one('empty value', ['a=1', 'b='], ['/dat/x/z'], {
    why: 'Postman\'s pm.cookies.get returns the text "undefined" for an empty cookie',
    ours: ({ console }) =>
      console.forEach(([, , cookies]) => {
        cookies.b = '';
      }),
  }),
  one(
    'Path: defaults to the request\'s directory and matches whole segments only',
    [
      'mac-dinh=1',
      'goc=1; Path=/',
      'sau=1; Path=/dat/x/y/z',
      'dung=1; Path=/dat/x/y',
      'khac=1; Path=/khac',
      'gach=1; Path=/dat/',
      'khong-gach=1; Path=/dat',
      'tuong-doi=1; Path=x',
      'trong=1; Path=',
      'hoa=1; PATH=/DAT',
    ],
    ['/', '/dat', '/dat/', '/dat/x/y/z', '/khac/a', '/datx', '/DAT/x'],
  ),
  one('Domain: only the host being called is accepted', [
    'a=1; Domain=127.0.0.1',
    'b=1; Domain=.127.0.0.1',
    'c=1; Domain=localhost',
    'd=1; Domain=example.com',
    'e=1; Domain=',
    'f=1; Domain=0.0.1',
  ]),
  one('Expires and Max-Age', [
    'a=1; Expires=Wed, 09 Jun 2100 10:18:14 GMT',
    'b=1; Expires=Wed, 09 Jun 2021 10:18:14 GMT',
    'c=1; Max-Age=0',
    'd=1; Max-Age=-5',
    'e=1; Max-Age=100000',
    'f=1; Max-Age=abc',
    'g=1; Expires=hom qua',
    'h=1; Max-Age=100000; Expires=Wed, 09 Jun 2021 10:18:14 GMT',
    'i=1; Max-Age=0; Expires=Wed, 09 Jun 2100 10:18:14 GMT',
    'j=1; Expires=0',
    'k=1; Expires=Wed, 09-Jun-2100 10:18:14 GMT',
    'l=1; Max-Age="5000"',
    'm=1; Max-Age=5000.5',
  ]),
  one('Secure is still sent over http to the local machine; HttpOnly and SameSite do not block', [
    'a=1; Secure',
    'b=1; HttpOnly',
    'c=1; SameSite=Strict',
    'd=1; SameSite=None',
    'e=1; SameSite=None; Secure',
    'f=1; secure; httponly; samesite=lax',
    'g=1; Partitioned; Priority=High',
    'h=1;Path=/;HttpOnly',
    'i=1; Secure=false',
  ]),
  one(
    'send order: longer paths first, then by creation; same name on different paths sends both',
    [
      'z=1; Path=/',
      'a=1; Path=/dat',
      'm=1; Path=/dat/x',
      'b=1; Path=/',
      'z=2; Path=/',
      'c=1; Path=/dat/x',
      'm=2; Path=/dat/x',
      'a=goc; Path=/',
      'A=hoa; Path=/',
    ],
    ['/dat/x/z', '/dat', '/z'],
  ),
  {
    name: 'overwrite and delete with a later response',
    replies: {
      '/1': set('a=1; Path=/', 'b=1; Path=/', 'c=1; Path=/'),
      '/2': set('b=2; Path=/'),
      '/3': set('a=; Path=/; Max-Age=0', 'c=x; Path=/khac; Max-Age=0'),
      '/4': set('b=3; Path=/; Expires=Thu, 01 Jan 1970 00:00:00 GMT'),
      '/5': set(),
    },
    collection: { event: [show], item: ['/1', '/2', '/3', '/4', '/5'].map(get) },
  },
  one('__Secure- and __Host- breaking the rules are rejected', ['__Secure-a=1', '__Host-b=1; Path=/', '__Host-c=1; Secure; Path=/; Domain=127.0.0.1', 'd=1']),
  one('__Host- without Path is rejected', ['__Host-a=1; Secure', 'b=1'], ['/dat/x/z'], {
    replies: { '/dat': set('__Host-a=1; Secure', 'b=1'), '/dat/x': { body: 'xong' } },
    collection: { event: [show], item: ['/dat', '/dat/x'].map(get) },
    why: 'RFC 6265bis requires an explicit Path=/. Postman also accepts it when the default directory is /',
    ours: ({ requests, console }) => {
      const cookie = requests[1].headers.find(([name]) => name === 'Cookie');
      cookie[1] = 'b=1';
      console.forEach(([, , cookies]) => delete cookies['__host-a']);
    },
  }),
  one('a cookie written directly in Vietnamese', ['a=bưởi'], ['/dat/x/z'], {
    why: 'Response headers are read as UTF-8 instead of Latin-1. The bytes sent back to the server are the same',
    ours: ({ console }) =>
      console.forEach(([, , cookies]) => {
        cookies.a = 'bưởi';
      }),
  }),
  one('Expires is a date that does not exist', ['a=1; Expires=Mon, 31 Feb 2022 10:18:14 GMT', 'b=1'], ['/dat/x/z'], {
    why: 'Postman reads 31 Feb as 3 Mar so treats the cookie as expired. RFC 6265 section 5.1.1 requires ignoring invalid dates, making it a session cookie',
    ours: ({ requests, console }) => {
      requests[1].headers.find(([name]) => name === 'Cookie')[1] = 'a=1; b=1';
      console.forEach(([, , cookies]) => {
        cookies.a = '1';
      });
    },
  }),
];
