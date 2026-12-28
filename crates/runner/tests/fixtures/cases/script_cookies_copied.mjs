// Scripts copying cookies elsewhere: as text, as objects, piece by piece.
import { run } from '../helpers.mjs';

const B = { name: 'B', request: '__BASE__/b' };
const reply = (...cookies) => ({ headers: cookies.map((cookie) => ['Set-Cookie', cookie]), body: '' });

export default [
  run('copying every cookie with String: the next request has them all', {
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
  run('reading an expiring cookie and setting that object back', {
    reply: reply('v=1; Path=/; Max-Age=3600'),
    after: [B],
    test: () => {
        pm.cookies.jar().set('__BASE__/', pm.cookies.one('v'), (error, cookie) => console.log(error, cookie.name, cookie.maxAge, cookie.expires > new Date(), pm.cookies.one('v').expires > new Date()));
      },
  }),
  run('semicolons and equals in names and values do not become attributes', {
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
  run('script-set maxAge: positive keeps, 0 deletes', {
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
    ...run('reading a session cookie and setting that object back', {
      reply: reply('s=1; Path=/; HttpOnly'),
      after: [B],
      test: () => {
        pm.cookies.jar().set('__BASE__/', pm.cookies.one('s'), (error, cookie) => console.log(error, cookie.name));
      },
    }),
    why: 'Postman treats maxAge 0 on a cookie without Max-Age as delete, so a script moving a session elsewhere loses it',
    ours: ({ requests }) => { requests[1].headers.push(['Cookie', 's=1']); },
  },
];
