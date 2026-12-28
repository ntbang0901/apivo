// File name, content type and assertions by status of responses. Scripts build responses inside the case to try many shapes.
import { script } from '../helpers.mjs';

const response = (code, reason) => ({ status: code, reason, body: '' });
const checks = ['ok', 'accepted', 'withoutContent', 'badRequest', 'unauthorized', 'forbidden', 'notFound', 'notAcceptable', 'rateLimited'];
const tests = script('test', `for (const name of ${JSON.stringify(checks)}) {`, "pm.test(name, () => pm.response.to.be[name]);", "pm.test('not ' + name, () => pm.response.to.not.be[name]);", '}');
const make = (name, ...lines) => ({
  name,
  collection: { item: [{ name: 'A', event: [script('prerequest', "const { Response } = require('postman-collection');", ...lines, 'pm.execution.skipRequest();')], request: '__BASE__/a' }] },
});

export default [
  {
    name: 'named assertions compare both reason and code',
    replies: { '/0': response(200, 'OK'), '/1': response(201, 'OK'), '/2': response(200, 'Not Found'), '/3': response(200, 'Lý do riêng'), '/4': response(204, 'No Content'), '/5': response(406, 'Not Acceptable') },
    collection: { event: [tests], item: [0, 1, 2, 3, 4, 5].map((at) => ({ name: String(at), request: `__BASE__/${at}` })) },
  },
  {
    name: 'named assertions without a response',
    collection: { event: [tests], item: [{ name: 'A', request: 'http://127.0.0.1:1/' }] },
  },
  make(
    'contentInfo for many content types',
    "for (const type of ['', 'text/xml; charset=UTF-8', 'application/xhtml+xml', 'image/svg+xml', 'audio/mpeg', 'video/mp4', 'text/csv', 'application/x-yaml', 'application/gzip', 'multipart/form-data', 'font/woff2', 'la/lung']) {",
    "const response = new Response({ code: 200, header: [{ key: 'Content-Type', value: type }], body: 'x' });",
    'console.log(response.contentInfo(), response.dataURI());',
    '}',
  ),
  make(
    'file name from Content-Disposition',
    "for (const value of ['attachment; filename=\"a;b.pdf\"', 'attachment; filename=a.pdf', \"attachment; filename*=UTF-8''t.pdf\", 'attachment; filename = \"a\\\\\"b.pdf\"', 'inline', 'filename=a.pdf', 'attachment; filename=\"\"']) {",
    "const response = new Response({ code: 200, header: [{ key: 'Content-Type', value: 'application/pdf' }, { key: 'Content-Disposition', value }], body: 'x' });",
    'console.log(response.contentInfo().fileName);',
    '}',
  ),
];
