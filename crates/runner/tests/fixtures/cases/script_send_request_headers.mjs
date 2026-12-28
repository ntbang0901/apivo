// pm.sendRequest: every way of calling, every header and body shape, what comes back, network errors, using results in the main request.
import { script } from '../helpers.mjs';

const base = "const base = pm.environment.get('base');";
const get = (name, listen, code, request = `{{base}}/${name}`) => ({ name, event: [script(listen, base, ...[code].flat())], request });
const before = (code) => get('chinh', 'prerequest', code, '{{base}}/chinh?t={{token}}');
const environment = { base: '__BASE__', x: 'gia-tri' };
/** Sent in turn with callbacks, since the reference's command line (6.2.3) has no await to compare with. */
const chain = (...requests) => before(`const list = [${requests.join(', ')}]; const next = () => { if (list.length) pm.sendRequest(list.shift(), next); }; next();`);

export default [
  {
    name: 'a header object with null or undefined values is not sent',
    environment,
    collection: {
      item: [chain("{ url: base + '/h', header: { 'X-A': '1', 'X-B': undefined, 'X-C': null } }")],
    },
  },
  {
    name: 'same header in different cases, empty string values and a Header object with null value',
    environment,
    collection: {
      item: [chain("{ url: base + '/h', header: { 'x-a': '1', 'X-A': '2', 'X-Rong': '' } }", "{ url: base + '/h', header: [{ key: 'X-Null', value: null }, { key: 'X-Tat', value: '1', disabled: true }] }")],
    },
  },
  {
    name: 'resend with the sent request\'s headers: the old length and host are not copied',
    why: 'Postman drops every header when header is pm.request.headers; s1post sends them, except the old request\'s Content-Length and Host',
    ours: ({ requests }) => {
      const { headers } = requests[1];
      const [host] = headers.splice(2, 1);
      headers.unshift(['X-A', '1'], ['Content-Type', 'text/plain']);
      headers.push(host);
    },
    environment,
    collection: {
      item: [
        get('a', 'test', "pm.sendRequest({ url: base + '/lai', method: 'GET', header: pm.request.headers }, (error, response) => console.log(error, response.code));", {
          method: 'POST',
          url: '{{base}}/a',
          header: [{ key: 'X-A', value: '1' }],
          body: { mode: 'raw', raw: 'nội dung' },
        }),
      ],
    },
  },
];
