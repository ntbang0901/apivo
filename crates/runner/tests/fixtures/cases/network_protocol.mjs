// Receiving responses: decompression, bodyless responses, unusual status lines and headers, HTTP versions.
import { script } from '../helpers.mjs';

const show = script(
  'test',
  "console.log(pm.info.requestName, pm.response.code, pm.response.reason(), pm.response.headers.get('Content-Encoding'), pm.response.text());",
);

export default [
  {
    name: 'HTTP/2 chosen for an http:// URL still sends HTTP/1.1',
    replies: { '/a': { body: 'xong' } },
    collection: {
      event: [show],
      item: ['http1', 'auto', 'http2'].map((protocolVersion) => ({
        name: protocolVersion,
        request: '__BASE__/a',
        protocolProfileBehavior: { protocolVersion },
      })),
    },
  },
  {
    name: 'insecureHTTPParser: off rejects, on accepts control characters in headers',
    replies: { '/a': { headers: [['X-A', 'a\u0001b']], body: 'xong' } },
    collection: {
      event: [script('test', "console.log(pm.info.requestName, pm.response.code, pm.response.headers && pm.response.headers.get('X-A'));")],
      item: [false, true].map((insecureHTTPParser) => ({
        name: String(insecureHTTPParser),
        request: '__BASE__/a',
        protocolProfileBehavior: { insecureHTTPParser },
      })),
    },
  },
];
