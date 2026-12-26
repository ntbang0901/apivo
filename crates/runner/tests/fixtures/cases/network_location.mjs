// Location của server viết đủ kiểu: đi tới đúng địa chỉ nào.
import { script } from '../helpers.mjs';

const show = script('test', 'console.log(pm.info.requestName, pm.response.text());');
const goes = (value) => ({ status: 302, headers: value === undefined ? [] : [['Location', value]], body: 'đã chuyển' });
const arrived = { body: 'đến nơi' };

/** Mỗi Location là một request riêng, đều bắt đầu từ /x/y/<số>?z=1. */
const each = (locations, targets = []) => ({
  replies: { ...Object.fromEntries(targets.map((path) => [path, arrived])), ...Object.fromEntries(locations.map((value, at) => [`/x/y/${at}`, goes(value)])) },
  collection: { event: [show], item: locations.map((value, at) => ({ name: `"${value}"`, request: { method: 'GET', url: `__BASE__/x/y/${at}?z=1` } })) },
});

const dots = 'RFC 3986 mục 5.2.4 bắt gộp ./ và ../ khi ghép Location tương đối, trình duyệt và curl cũng vậy. Postman gửi nguyên';

export default [
  {
    name: 'tương đối, bắt đầu bằng gạch chéo, tuyệt đối',
    ...each(['b', '/b', 'c/d?e=1', '__BASE__/b?x=1', '__BASE__', '__BASE__?a=1'], ['/b', '/x/y/b', '/x/y/c/d', '/']),
  },
  {
    name: 'chỉ có query thì quay lại đúng đường dẫn cũ',
    replies: { '/a/b': [goes('?q=1'), arrived] },
    collection: { event: [show], item: [{ name: 'A', request: '__BASE__/a/b?z=1' }] },
  },
  { name: 'phần sau dấu # không gửi đi', ...each(['/b#goc', '/b?x=1#y=2', '/b#/a?b'], ['/b']) },
  {
    name: 'dấu cách, ký tự đã mã hóa, dấu cộng, phần trăm lẻ',
    ...each(
      ['/a b?c d=e f', '/%C4%91?x=%E1%BB%95', '/a+b;c=1?d=a+b&e=;', '/100%/%zz?x=%', '/a:b', '  /b  ', '/A?B=C'],
      ['/b', '/a%20b', '/%C4%91', '/a+b;c=1', '/100%/%zz', '/a:b', '/A'],
    ),
  },
  {
    name: 'hai Location thì theo cái đầu, tên header viết thường vẫn nhận',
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
    name: 'Location viết thẳng tiếng Việt',
    why: 'Postman đọc header theo Latin-1 rồi mã hóa lần nữa nên tới sai chỗ. Ta đọc theo UTF-8 nên tới đúng đường dẫn server viết',
    ours: ({ requests }) => {
      requests[1].line = 'GET /x/y/%C4%91%C6%B0%E1%BB%9Dng/%E1%BB%95i?t%C3%AAn=b%C6%B0%E1%BB%9Fi HTTP/1.1';
    },
    ...each(['đường/ổi?tên=bưởi'], ['/x/y/%C4%91%C6%B0%E1%BB%9Dng/%E1%BB%95i', '/x/y/%C3%84%C2%91%C3%86%C2%B0%C3%A1%C2%BB%C2%9Dng/%C3%A1%C2%BB%C2%95i']),
  },
  {
    name: 'dấu chấm ở đầu Location tương đối',
    why: dots,
    ours: ({ requests }) => {
      ['/x/y/b', '/x/b', '/b'].forEach((path, at) => { requests[at * 2 + 1].line = `GET ${path} HTTP/1.1`; });
    },
    ...each(['./b', '../b', '../../../../b'], ['/b', '/x/b', '/x/y/b', '/x/y/./b', '/x/y/../b', '/x/y/../../../../b']),
  },
  {
    name: 'dấu chấm ở giữa đường dẫn',
    why: dots,
    ours: ({ requests }) => {
      requests[1].line = 'GET /x/z HTTP/1.1';
    },
    ...each(['/x/./y/../z', '__BASE__/a/../b/./c'], ['/x/z', '/x/./y/../z', '/a/../b/./c']),
  },
  {
    name: 'ký tự lạ trong Location',
    ...each(['/a"b<c>{d}`[e]', '/a|b^c', "/it's?x='", '/a?x=|{d}^`'], ['/a%22b%3Cc%3E%7Bd%7D%60[e]', '/a|b^c', "/it's", '/a%7Cb%5Ec', '/it%27s', '/a']),
  },
  {
    name: 'Location có cổng không tồn tại',
    replies: { '/a': goes('http://127.0.0.1:99999/x'), '/b': arrived },
    collection: { event: [show], item: ['a', 'b'].map((path) => ({ name: path, request: `__BASE__/${path}` })) },
  },
];
