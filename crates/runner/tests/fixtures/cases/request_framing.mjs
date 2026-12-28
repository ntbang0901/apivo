// Host, Content-Length, Transfer-Encoding and requests that must be rejected before sending.
import { script } from '../helpers.mjs';

const url = '__BASE__/a';
const h = (key, value) => ({ key, value });
const get = (...header) => ({ item: [{ name: 'A', request: { method: 'GET', url, header } }] });
const raw = { mode: 'raw', raw: 'x=1' };
const hidden = (name, request) => ({ item: [{ name: 'A', protocolProfileBehavior: { disabledSystemHeaders: { [name]: true } }, request: { method: 'GET', url, ...request } }] });

export default [
  { name: 'an empty typed Host header uses the URL\'s host', collection: get(h('Host', '')) },
  { name: 'control characters in a header value are an error', collection: get(h('X-A', 'a\u0001b')) },
  { name: 'turn off the added Host header', collection: hidden('host') },
  { name: 'turn off the added Content-Length without a body', collection: hidden('content-length', { method: 'POST' }) },
  {
    name: 'a Transfer-Encoding other than chunked keeps Content-Length',
    collection: { item: [{ name: 'A', request: { method: 'POST', url, header: [h('Transfer-Encoding', 'identity')], body: raw } }] },
  },
  {
    name: 'the ws protocol in an HTTP request is an error',
    why: 'This Postman error has no code. We add one so scripts and reports can tell it apart',
    ours: ({ networkErrors }) => {
      networkErrors[0].code = 'ERR_INVALID_PROTOCOL';
    },
    environment: { base: '__BASE__' },
    collection: { item: [{ name: 'A', event: [script('prerequest', "pm.environment.set('ws', pm.environment.get('base').replace('http', 'ws'));")], request: '{{ws}}/a' }] },
  },
];
