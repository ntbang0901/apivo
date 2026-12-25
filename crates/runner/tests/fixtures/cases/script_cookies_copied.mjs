// Script chép cookie sang chỗ khác: bằng chữ, bằng object, bằng từng phần.
import { run } from '../helpers.mjs';

const B = { name: 'B', request: '__BASE__/b' };
const reply = (...cookies) => ({ headers: cookies.map((cookie) => ['Set-Cookie', cookie]), body: '' });

export default [
  run('chép mọi cookie bằng String: request sau vẫn có đủ', {
    reply: reply('s=1; Path=/', 'v=a b+c==; Path=/x; Max-Age=3600; HttpOnly'),
    after: [B, { name: 'C', request: '__BASE__/y/c' }],
    test: () => {
      const jar = pm.cookies.jar();
      jar.getAll('__BASE__/x', (error, all) => {
        all.each((cookie) => {
          console.log(String(cookie), cookie.maxAge, cookie.expires);
          jar.set('__BASE__/y/', String(cookie).replace('Path=/x', 'Path=/y'), () => {});
        });
      });
    },
  }),
  run('đọc lại cookie có hạn rồi đặt lại chính object đó', {
    reply: reply('v=1; Path=/; Max-Age=3600'),
    after: [B],
    test: () => {
        pm.cookies.jar().set('__BASE__/', pm.cookies.one('v'), (error, cookie) => console.log(error, cookie.name, cookie.maxAge, cookie.expires > new Date(), pm.cookies.one('v').expires > new Date()));
      },
  }),
  run('dấu chấm phẩy và dấu bằng trong tên và giá trị không thành thuộc tính', {
    after: [B],
    pre: () => {
      const jar = pm.cookies.jar();
      jar.set('__BASE__/', 'a', 'x=y; Path=/q; Max-Age=0', () => {
        jar.set('__BASE__/', { name: 'b', value: '1; Domain=khac.test', path: '/' }, () => {
          jar.get('__BASE__/', 'a', (error, value) => console.log(value));
        });
      });
    },
  }),
  run('maxAge do script đặt: có tuổi thì còn, bằng 0 thì xóa', {
    reply: reply('a=1; Path=/', 'b=1; Path=/', 'c=1; Path=/'),
    after: [B],
    test: () => {
      const jar = pm.cookies.jar();
      jar.set('__BASE__/', { name: 'a', value: '2', path: '/', maxAge: 100 }, () => {
        jar.set('__BASE__/', { name: 'b', value: '2', path: '/', maxAge: 0 }, () => {
          jar.set('__BASE__/', 'c=2; Path=/; Max-Age=0', () => {});
        });
      });
    },
  }),
  {
    ...run('đọc cookie của phiên rồi đặt lại chính object đó', {
      reply: reply('s=1; Path=/; HttpOnly'),
      after: [B],
      test: () => {
        pm.cookies.jar().set('__BASE__/', pm.cookies.one('s'), (error, cookie) => console.log(error, cookie.name));
      },
    }),
    why: 'Postman hiểu maxAge 0 của cookie không có Max-Age là xóa, nên script mang phiên đăng nhập sang chỗ khác lại làm mất nó',
    ours: ({ requests }) => { requests[1].headers.push(['Cookie', 's=1']); },
  },
];
