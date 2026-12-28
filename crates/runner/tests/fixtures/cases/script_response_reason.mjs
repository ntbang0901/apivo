// pm.response with real responses: status, reason, size, empty body, broken JSON, binary, non-UTF-8 charsets, network failure.
import { script } from '../helpers.mjs';

const type = (value) => ({ headers: [['Content-Type', value]] });
const label = 'console.log(pm.info.requestName);';
/** Each reply is a request, all running one script. */
const each = (code, replies) => ({
  collection: {
    event: [script('test', label, ...[code].flat())],
    item: Object.keys(replies).map((name, at) => ({ name, request: `__BASE__/${at}` })),
  },
  replies: Object.fromEntries(Object.values(replies).map((reply, at) => [`/${at}`, reply])),
});

export default [
  {
    name: 'the server sends no reason, codes Postman names differently',
    ...each('console.log(pm.response.status, pm.response.size().header);', {
      307: { status: 307, reason: '' },
      422: { status: 422, reason: '' },
      451: { status: 451, reason: '' },
    }),
  },
  {
    name: 'contentInfo of images, PDF, archives, Excel, CSS and JavaScript',
    newman: 'Newman 6.2.3 treats CSS as plain text',
    ...each('console.log(pm.response.contentInfo());', Object.fromEntries(
      ['image/png', 'application/pdf', 'application/zip', 'application/octet-stream', 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet', 'text/css', 'application/javascript', 'application/problem+json'].map((value) => [value, type(value)]),
    )),
  },
];
