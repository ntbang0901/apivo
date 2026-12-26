// Cookie đi qua nhiều request: redirect, đổi host, vòng lặp, cookie gõ tay, script.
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
const cookieOf = (request) => request.headers.find(([name]) => name === 'Cookie');
const jar = { '/a': set(['a=1; Path=/', 'b=2; Path=/']), '/b': done, '/c': done, '/d': done, '/e': done };

export default [
  {
    name: 'không đi theo redirect, mã 401 và 500 đều vẫn lưu cookie',
    replies: {
      '/login': to('/home', ['sid=1; Path=/']),
      '/401': set(['b=1; Path=/'], { status: 401 }),
      '/500': set(['c=1; Path=/'], { status: 500 }),
      '/sau': done,
    },
    collection: { event: [show], item: [send('/login', {}, { followRedirects: false }), send('/401'), send('/500'), send('/sau')] },
  },
  {
    name: 'cookie giữ qua các vòng lặp',
    iterations: 3,
    replies: { '/a': [set(['n=1; Path=/']), set(['n=2; Path=/']), set(['m=3; Path=/'])], '/b': done },
    collection: { event: [show], item: [send('/a'), send('/b')] },
  },
  {
    name: 'Cookie gõ tay khác tên thì ghép trước cookie trong kho',
    replies: jar,
    environment: { sid: 'tu-bien' },
    collection: {
      event: [show],
      item: [
        send('/a'),
        send('/b', typed(['Cookie', 'c=3; sid={{sid}}'])),
        send('/c', typed(['cookie', 'c=3; d=4'])),
        send('/d', typed(['Cookie', ''])),
        send('/e', { header: [{ key: 'Cookie', value: 'tat=1', disabled: true }] }),
      ],
    },
  },
  {
    name: 'Cookie gõ tay trùng tên với kho thì dùng cái gõ tay',
    why: 'Postman gửi cả hai cái cùng tên, server lấy cái nào là tùy server',
    ours: ({ requests }) => {
      cookieOf(requests[1])[1] = 'a=tay; b=2';
    },
    replies: jar,
    collection: { event: [show], item: [send('/a'), send('/b', typed(['Cookie', 'a=tay']))] },
  },
];
