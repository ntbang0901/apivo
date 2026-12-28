// Pre-request scripts assign empty values to each part of the request.
import { script } from '../helpers.mjs';

const edit = (name, code, request) => ({ name, event: [script('prerequest', ...[code].flat())], request });
const header = Object.entries({ 'X-One': '1', 'X-Two': '2', 'X-Three': '3' }).map(([key, value]) => ({ key, value }));

export default [
  {
    name: 'url, method and headers assigned from unset variables become empty, not the old value',
    why: 'Postman has no error code for an empty URL; s1post says why it was not sent',
    ours: ({ networkErrors }) => {
      networkErrors[0].code = 'the URL is empty';
    },
    collection: {
      item: ['url', 'method', 'headers'].map((part) =>
        edit(part, `pm.request.${part} = pm.environment.get('khong_co');`, { method: 'PATCH', url: '__BASE__/a', header }),
      ),
    },
  },
  {
    name: 'assigning null or empty string to body sends none; deleting body or assigning empty auth sends as before',
    collection: {
      item: ["pm.request.body = null;", "pm.request.body = '';", 'delete pm.request.body;', 'pm.request.body = undefined;', 'pm.request.auth = null;'].map((code) => ({
        name: code,
        event: [script('prerequest', code), script('test', "console.log(pm.request.body && pm.request.body.raw, pm.request.auth && pm.request.auth.type);")],
        request: {
          method: 'POST',
          url: '__BASE__/a',
          auth: { type: 'bearer', bearer: [{ key: 'token', value: 'cu' }] },
          body: { mode: 'raw', raw: 'noi dung' },
        },
      })),
    },
  },
  {
    name: 'later scripts of the request also see what was assigned empty as empty',
    collection: {
      event: [script('prerequest', "pm.request.body = null; pm.request.headers = null; pm.request.method = '';")],
      item: [
        {
          name: 'a',
          event: [script('prerequest', 'console.log(Boolean(pm.request.body && pm.request.body.raw), pm.request.headers.count()); pm.request.headers.add({ key: "X-Moi", value: "1" });')],
          request: { method: 'PUT', url: '__BASE__/a', header, body: { mode: 'raw', raw: 'noi dung' } },
        },
      ],
    },
  },
];
