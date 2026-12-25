// Nhận response: giải nén, response không có body, dòng đầu và header lạ, phiên bản HTTP.
import { script } from '../helpers.mjs';

const show = script(
  'test',
  "console.log(pm.info.requestName, pm.response.code, pm.response.reason(), pm.response.headers.get('Content-Encoding'), pm.response.text());",
);

export default [
  {
    name: 'chọn HTTP/2 nhưng URL là http:// thì vẫn gửi bằng HTTP/1.1',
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
    name: 'insecureHTTPParser: tắt thì từ chối, bật thì nhận ký tự điều khiển trong header',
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
