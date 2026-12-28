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
    name: 'JSON body with comments: stripped before sending, like a normal request',
    environment,
    collection: {
      item: [chain("{ url: base + '/b', method: 'POST', body: { mode: 'raw', raw: '{\"a\": 1 /* ghi chú */ }', options: { raw: { language: 'json' } } } }")],
    },
  },
];
