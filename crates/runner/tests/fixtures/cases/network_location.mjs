// The server's Location written in every way: which address is reached.
import { script } from '../helpers.mjs';

const show = script('test', 'console.log(pm.info.requestName, pm.response.text());');
const goes = (value) => ({ status: 302, headers: value === undefined ? [] : [['Location', value]], body: 'đã chuyển' });
const arrived = { body: 'đến nơi' };

/** Each Location is its own request, all starting from /x/y/<number>?z=1. */
const each = (locations, targets = []) => ({
  replies: { ...Object.fromEntries(targets.map((path) => [path, arrived])), ...Object.fromEntries(locations.map((value, at) => [`/x/y/${at}`, goes(value)])) },
  collection: { event: [show], item: locations.map((value, at) => ({ name: `"${value}"`, request: { method: 'GET', url: `__BASE__/x/y/${at}?z=1` } })) },
});

const dots = 'RFC 3986 section 5.2.4 requires resolving ./ and ../ when joining a relative Location, as browsers and curl do. Postman sends it as is';

export default [
  {
    name: 'relative, starting with a slash, absolute',
    ...each(['b', '/b', 'c/d?e=1', '__BASE__/b?x=1', '__BASE__', '__BASE__?a=1'], ['/b', '/x/y/b', '/x/y/c/d', '/']),
  },
  {
    name: 'a query alone returns to the same path',
    replies: { '/a/b': [goes('?q=1'), arrived] },
    collection: { event: [show], item: [{ name: 'A', request: '__BASE__/a/b?z=1' }] },
  },
  { name: 'the part after # is not sent', ...each(['/b#goc', '/b?x=1#y=2', '/b#/a?b'], ['/b']) },
  {
    name: 'spaces, encoded characters, plus, stray percent',
    ...each(
      ['/a b?c d=e f', '/%C4%91?x=%E1%BB%95', '/a+b;c=1?d=a+b&e=;', '/100%/%zz?x=%', '/a:b', '  /b  ', '/A?B=C'],
      ['/b', '/a%20b', '/%C4%91', '/a+b;c=1', '/100%/%zz', '/a:b', '/A'],
    ),
  },
  {
    name: 'with two Location headers the first wins; a lowercase header name works',
    replies: {
      '/a': {
        status: 302,
        headers: [
          ['Location', '/b'],
          ['Location', '/c'],
        ],
      },
      '/d': { status: 302, headers: [['LOCATION', '/b']] },
      '/b': arrived,
      '/c': arrived,
    },
    collection: { event: [show], item: ['a', 'd'].map((path) => ({ name: path, request: `__BASE__/${path}` })) },
  },
  {
    name: 'Location written directly in Vietnamese',
    why: 'Postman reads headers as Latin-1 and encodes again, landing wrong. We read UTF-8 and reach the path the server wrote',
    ours: ({ requests }) => {
      requests[1].line = 'GET /x/y/%C4%91%C6%B0%E1%BB%9Dng/%E1%BB%95i?t%C3%AAn=b%C6%B0%E1%BB%9Fi HTTP/1.1';
    },
    ...each(['đường/ổi?tên=bưởi'], ['/x/y/%C4%91%C6%B0%E1%BB%9Dng/%E1%BB%95i', '/x/y/%C3%84%C2%91%C3%86%C2%B0%C3%A1%C2%BB%C2%9Dng/%C3%A1%C2%BB%C2%95i']),
  },
  {
    name: 'dots at the start of a relative Location',
    why: dots,
    ours: ({ requests }) => {
      ['/x/y/b', '/x/b', '/b'].forEach((path, at) => { requests[at * 2 + 1].line = `GET ${path} HTTP/1.1`; });
    },
    ...each(['./b', '../b', '../../../../b'], ['/b', '/x/b', '/x/y/b', '/x/y/./b', '/x/y/../b', '/x/y/../../../../b']),
  },
  {
    name: 'dots in the middle of the path',
    why: dots,
    ours: ({ requests }) => {
      requests[1].line = 'GET /x/z HTTP/1.1';
    },
    ...each(['/x/./y/../z', '__BASE__/a/../b/./c'], ['/x/z', '/x/./y/../z', '/a/../b/./c']),
  },
  {
    name: 'unusual characters in Location',
    ...each(['/a"b<c>{d}`[e]', '/a|b^c', "/it's?x='", '/a?x=|{d}^`'], ['/a%22b%3Cc%3E%7Bd%7D%60[e]', '/a|b^c', "/it's", '/a%7Cb%5Ec', '/it%27s', '/a']),
  },
  {
    name: 'Location with a port that does not exist',
    replies: { '/a': goes('http://127.0.0.1:99999/x'), '/b': arrived },
    collection: { event: [show], item: ['a', 'b'].map((path) => ({ name: path, request: `__BASE__/${path}` })) },
  },
];
