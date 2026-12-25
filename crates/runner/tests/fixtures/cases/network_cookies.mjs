// Set-Cookie: giữ cookie nào, gửi lại cho đường dẫn nào, theo thứ tự nào.
import { script } from '../helpers.mjs';

const show = script('test', 'console.log(pm.info.requestName, pm.cookies.toObject());');
const set = (...values) => ({ headers: values.map((value) => ['Set-Cookie', value]), body: 'xong' });
const get = (path) => ({ name: path, request: `__BASE__${path}` });
/** /dat/x/y đặt cookie; các đường dẫn sau cho thấy cookie nào được gửi lại. */
const one = (name, values, paths = ['/dat/x/z'], more = {}) => ({
  name,
  replies: { '/dat/x/y': set(...values), ...Object.fromEntries(paths.map((path) => [path, { body: 'xong' }])) },
  collection: { event: [show], item: ['/dat/x/y', ...paths].map(get) },
  ...more,
});

export default [
  one('giá trị có nháy, dấu bằng, dấu phẩy, dấu cách, JSON', [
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
  one('giá trị trống', ['a=1', 'b='], ['/dat/x/z'], {
    why: 'pm.cookies.get của Postman trả về chữ "undefined" cho cookie có giá trị trống',
    ours: ({ console }) =>
      console.forEach(([, , cookies]) => {
        cookies.b = '';
      }),
  }),
  one(
    'Path: mặc định là thư mục của request, chỉ khớp nguyên từng đoạn',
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
  one('Domain: chỉ nhận đúng host đang gọi', [
    'a=1; Domain=127.0.0.1',
    'b=1; Domain=.127.0.0.1',
    'c=1; Domain=localhost',
    'd=1; Domain=example.com',
    'e=1; Domain=',
    'f=1; Domain=0.0.1',
  ]),
  one('Expires và Max-Age', [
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
  one('Secure vẫn gửi qua http tới chính máy mình; HttpOnly, SameSite không chặn', [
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
    'thứ tự gửi: path dài trước, rồi theo lúc đặt; trùng tên khác path gửi cả hai',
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
    name: 'ghi đè và xóa bằng response sau',
    replies: {
      '/1': set('a=1; Path=/', 'b=1; Path=/', 'c=1; Path=/'),
      '/2': set('b=2; Path=/'),
      '/3': set('a=; Path=/; Max-Age=0', 'c=x; Path=/khac; Max-Age=0'),
      '/4': set('b=3; Path=/; Expires=Thu, 01 Jan 1970 00:00:00 GMT'),
      '/5': set(),
    },
    collection: { event: [show], item: ['/1', '/2', '/3', '/4', '/5'].map(get) },
  },
  one('__Secure- và __Host- sai quy tắc thì không nhận', ['__Secure-a=1', '__Host-b=1; Path=/', '__Host-c=1; Secure; Path=/; Domain=127.0.0.1', 'd=1']),
  one('__Host- thiếu Path thì không nhận', ['__Host-a=1; Secure', 'b=1'], ['/dat/x/z'], {
    replies: { '/dat': set('__Host-a=1; Secure', 'b=1'), '/dat/x': { body: 'xong' } },
    collection: { event: [show], item: ['/dat', '/dat/x'].map(get) },
    why: 'RFC 6265bis đòi phải viết rõ Path=/. Postman nhận khi thư mục mặc định cũng là /',
    ours: ({ requests, console }) => {
      const cookie = requests[1].headers.find(([name]) => name === 'Cookie');
      cookie[1] = 'b=1';
      console.forEach(([, , cookies]) => delete cookies['__host-a']);
    },
  }),
  one('cookie viết thẳng tiếng Việt', ['a=bưởi'], ['/dat/x/z'], {
    why: 'Header response đọc theo UTF-8 thay vì Latin-1. Byte gửi lại cho server thì giống nhau',
    ours: ({ console }) =>
      console.forEach(([, , cookies]) => {
        cookies.a = 'bưởi';
      }),
  }),
  one('Expires là ngày không có thật', ['a=1; Expires=Mon, 31 Feb 2022 10:18:14 GMT', 'b=1'], ['/dat/x/z'], {
    why: 'Postman hiểu 31 Feb là 3 Mar nên coi cookie đã hết hạn. RFC 6265 mục 5.1.1 bắt bỏ qua ngày sai, cookie thành cookie phiên',
    ours: ({ requests, console }) => {
      requests[1].headers.find(([name]) => name === 'Cookie')[1] = 'a=1; b=1';
      console.forEach(([, , cookies]) => {
        cookies.a = '1';
      });
    },
  }),
];
