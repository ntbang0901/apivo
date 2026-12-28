// Redirects: how method and body travel on, where it stops, what the test script sees.
import { script } from '../helpers.mjs';

const show = script(
  'test',
  'console.log(pm.info.requestName, pm.response.code, pm.response.reason(), pm.response.text(), pm.request.method, pm.request.url.toString());',
);
const showAny = script('test', 'console.log(pm.info.requestName, pm.response.code);');

const to = (status, path) => ({ status, headers: [['Location', path]], body: 'đã chuyển' });
const usual = [301, 302, 303, 307, 308];
const arrived = { body: 'đến nơi' };
const moved = (...statuses) => ({ ...Object.fromEntries(statuses.map((status) => [`/r${status}`, to(status, '/b')])), '/b': arrived });
const json = { mode: 'raw', raw: '{"a":"ộ"}', options: { raw: { language: 'json' } } };
const form = { mode: 'urlencoded', urlencoded: [{ key: 'a', value: 'b c' }] };
const multipart = { mode: 'formdata', formdata: [{ key: 'a', value: 'b c', type: 'text' }] };
const send = (method, status, more, settings) => ({
  name: `${method} ${status}`,
  request: { method, url: `__BASE__/r${status}`, ...more },
  ...(settings && { protocolProfileBehavior: settings }),
});
const chain = { '/1': to(302, '/2'), '/2': to(302, '/3'), '/3': to(302, '/4'), '/4': { body: 'hết' } };
/** The reference leaves the error code empty on too many redirects. */
const named = ({ networkErrors }) => {
  for (const error of networkErrors) error.code = 'ERR_TOO_MANY_REDIRECTS';
};
const whyNamed = 'Postman has a message but no code. We use Node\'s existing code for this error so scripts and reports recognise it';

export default [
  {
    name: 'GET follows every 3xx with Location, 304 included',
    newman: 'Newman 6.2.3 reports an error when a 304 has a body',
    replies: moved(300, 304, 305, 306, 399, ...usual),
    collection: { event: [show], item: [300, 301, 302, 303, 304, 305, 306, 307, 308, 399].map((status) => send('GET', status)) },
  },
  {
    name: 'POST becomes a bodyless GET except on 307 and 308',
    replies: moved(...usual),
    collection: { event: [show], item: usual.map((status) => send('POST', status, { body: json })) },
  },
  {
    name: 'PUT, PATCH, DELETE with a body',
    replies: moved(...usual),
    collection: {
      event: [show],
      item: [
        send('PUT', 301, { body: json }),
        send('PUT', 307, { body: json }),
        send('PATCH', 302, { body: form }),
        send('PATCH', 308, { body: form }),
        send('DELETE', 303, { body: json }),
        send('DELETE', 307, { body: json }),
      ],
    },
  },
  {
    name: 'HEAD, OPTIONS, DELETE without a body',
    replies: moved(...usual),
    collection: {
      event: [show],
      item: [send('HEAD', 301), send('HEAD', 303), send('HEAD', 307), send('OPTIONS', 302), send('DELETE', 302), send('DELETE', 308)],
    },
  },
  {
    name: 'multipart body and typed Content-Type survive 307 and 308',
    replies: moved(307, 308),
    collection: {
      event: [show],
      item: [
        send('POST', 307, { body: multipart }),
        send('POST', 308, { header: [{ key: 'content-type', value: 'text/x-toi' }], body: { mode: 'raw', raw: 'xin chào' } }),
      ],
    },
  },
  {
    name: 'followOriginalHttpMethod keeps method and body',
    replies: moved(301, 302, 303),
    collection: {
      event: [show],
      item: [send('POST', 301, { body: json }), send('POST', 302, { body: form }), send('PUT', 303, { body: json }), send('DELETE', 302)].map((item) => ({
        ...item,
        protocolProfileBehavior: { followOriginalHttpMethod: true },
      })),
    },
  },
  {
    name: 'Referer: added, replacing a typed one, or removed by setting',
    replies: moved(302),
    collection: {
      event: [show],
      item: [
        { name: 'A', request: { method: 'GET', url: '__BASE__/r302?q=1' } },
        { name: 'B', request: { method: 'GET', url: '__BASE__/r302', header: [{ key: 'referer', value: 'http://toi/' }] } },
        { name: 'C', request: { method: 'GET', url: '__BASE__/r302' }, protocolProfileBehavior: { removeRefererHeaderOnRedirect: true } },
        {
          name: 'D',
          request: { method: 'GET', url: '__BASE__/r302', header: [{ key: 'referer', value: 'http://toi/' }] },
          protocolProfileBehavior: { removeRefererHeaderOnRedirect: true },
        },
      ],
    },
  },
  {
    name: 'Referer carries neither the # part nor user:password',
    why: 'RFC 9110 section 10.1.3 forbids sending these two. Postman sends both',
    ours: ({ requests }) => {
      for (const { headers } of [requests[1], requests[3]]) {
        const referer = headers.find(([name]) => name === 'Referer');
        referer[1] = referer[1].replace('u:p@', '').replace('#goc', '');
      }
    },
    replies: moved(302),
    collection: {
      event: [script('prerequest', "pm.variables.set('login', '__BASE__'.replace('//', '//u:p@'));")],
      item: ['__BASE__/r302?q=1#goc', '{{login}}/r302?q=1'].map((url) => ({ name: url, request: { method: 'GET', url } })),
    },
  },
  {
    name: 'followRedirects off on the collection, on again on folder and request',
    replies: moved(301, 302, 303, 307),
    collection: {
      protocolProfileBehavior: { followRedirects: false },
      event: [show],
      item: [
        send('GET', 302),
        send('POST', 303, { body: json }),
        send('GET', 301, {}, { followRedirects: true }),
        { name: 'F', protocolProfileBehavior: { followRedirects: true }, item: [send('GET', 307)] },
      ],
    },
  },
  {
    name: 'just enough maxRedirects',
    replies: chain,
    collection: {
      event: [showAny],
      item: [3, 4].map((max) => ({ name: `tối đa ${max}`, protocolProfileBehavior: { maxRedirects: max }, request: '__BASE__/1' })),
    },
  },
  {
    name: 'not enough maxRedirects',
    why: whyNamed,
    ours: named,
    replies: chain,
    collection: {
      event: [showAny],
      item: [0, 1, 2].map((max) => ({ name: `tối đa ${max}`, protocolProfileBehavior: { maxRedirects: max }, request: '__BASE__/1' })),
    },
  },
  {
    name: 'a redirect loop stops after 10 hops and the next request still runs',
    why: whyNamed,
    ours: named,
    replies: { '/x': to(302, '/y'), '/y': to(302, '/x'), '/b': arrived },
    collection: {
      event: [showAny],
      item: [
        { name: 'A', request: '__BASE__/x' },
        { name: 'B', request: '__BASE__/b' },
      ],
    },
  },
  {
    name: 'pm.sendRequest follows redirects too',
    replies: moved(301, 308),
    collection: {
      item: [
        {
          name: 'A',
          event: [
            script(
              'prerequest',
              "pm.sendRequest('__BASE__/r301', (error, response) => {",
              '  console.log(error, response.code, response.text());',
              "  pm.sendRequest({ url: '__BASE__/r308', method: 'POST', header: { 'X-Toi': '1' }, body: { mode: 'raw', raw: 'x' } }, (error, response) => console.log(error, response.code));",
              '});',
            ),
          ],
          request: '__BASE__/b',
        },
      ],
    },
  },
];
