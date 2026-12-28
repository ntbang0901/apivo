// Redirects not followed: turned off, or an unreachable target.
import { script } from '../helpers.mjs';

const show = script(
  'test',
  'console.log(pm.info.requestName, pm.response.code, pm.response.reason(), pm.response.text(), pm.request.method, pm.request.url.toString());',
);
const showAny = script('test', 'console.log(pm.info.requestName, pm.response.code);');

const to = (status, path) => ({ status, headers: [['Location', path]], body: 'đã chuyển' });
const arrived = { body: 'đến nơi' };
const moved = (...statuses) => ({ ...Object.fromEntries(statuses.map((status) => [`/r${status}`, to(status, '/b')])), '/b': arrived });
const send = (method, status, more, settings) => ({
  name: `${method} ${status}`,
  request: { method, url: `__BASE__/r${status}`, ...more },
  ...(settings && { protocolProfileBehavior: settings }),
});

export default [
  {
    name: 'followRedirects holds the text "false"',
    why: 'Hand-edited collection files sometimes use text for booleans. Postman treats the text "false" as on',
    ours: ({ requests, console }) => {
      requests.pop();
      console[0].splice(2, 3, 302, 'Found', 'đã chuyển');
    },
    replies: moved(302),
    collection: { event: [show], item: [send('GET', 302, {}, { followRedirects: 'false' })] },
  },
  {
    name: 'redirect to an unreachable place',
    replies: { '/a': to(302, 'http://127.0.0.1:1/x'), '/b': arrived },
    collection: {
      event: [showAny],
      item: [
        { name: 'A', request: '__BASE__/a' },
        { name: 'B', request: '__BASE__/b' },
      ],
    },
  },
];
