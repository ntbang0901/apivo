// Script chạy trước khi gửi sửa body: sửa tại chỗ, thay cả body, đổi kiểu, thêm vào request chưa có body.
import { script } from '../helpers.mjs';

const edit = (name, code, body, header) => ({
  name,
  event: [script('prerequest', ...[code].flat())],
  request: { method: 'POST', url: '__BASE__/a', ...(header && { header }), ...(body && { body }) },
});
const raw = (text, language) => ({ mode: 'raw', raw: text, ...(language && { options: { raw: { language } } }) });
const pairs = (list) => list.map(([key, value, more]) => ({ key, value, ...more }));
const environment = { x: 'giá trị' };
const upload = (src) => ({ mode: 'formdata', formdata: [{ key: 'f', type: 'file', src }] });
// Có gõ Content-Type thì hai bên xếp header giống nhau, nên ca body là file chỉ còn nói về nội dung.
const typed = pairs([['Content-Type', 'x/y']]);

export default [
  {
    name: 'body raw: sửa tại chỗ, gán chuỗi, gán object, update',
    environment,
    collection: {
      item: [
        edit('sửa JSON', "const body = JSON.parse(pm.request.body.raw); body.them = '{{x}}'; body.luc = [1, null]; pm.request.body.raw = JSON.stringify(body);", raw('{"a":1}', 'json')),
        edit('gán chuỗi', "pm.request.body = 'chuỗi {{x}}';", raw('cũ')),
        edit('gán object có mode', "pm.request.body = { mode: 'raw', raw: 'x={{x}}' };", raw('cũ', 'xml')),
        edit('update bằng chuỗi', "pm.request.body.update('mới {{x}}');", raw('cũ', 'json')),
        edit('update bằng object', "pm.request.body.update({ mode: 'raw', raw: '{\"b\":2}', options: { raw: { language: 'json' } } });", raw('cũ')),
        edit('raw là object', "pm.request.body.raw = { a: '{{x}}', b: [1] };", raw('cũ', 'json')),
        edit('thay ngoặc nhọn', "pm.request.body.raw = pm.request.body.raw.replace('{{y}}', 'thay tay');", raw('{{x}} {{y}}')),
      ],
    },
  },
  {
    name: 'request chưa có body thì script thêm được mọi kiểu',
    environment,
    collection: {
      item: [
        edit('raw json', "pm.request.body = { mode: 'raw', raw: '{}', options: { raw: { language: 'json' } } };"),
        edit('chuỗi', "pm.request.body = 'chữ';"),
        edit('RequestBody', "const { RequestBody } = require('postman-collection'); pm.request.body = new RequestBody({ mode: 'urlencoded', urlencoded: [{ key: 'a', value: '{{x}}' }] });"),
        edit('update của request', "pm.request.update({ url: pm.request.url.toString(), method: 'PUT', body: { mode: 'formdata', formdata: [{ key: 'a', value: '1', type: 'text' }] } });"),
      ],
    },
  },
  {
    name: 'body urlencoded: add, upsert, remove, bật tắt, update bằng chuỗi',
    environment,
    collection: {
      item: [
        edit(
          'từng ô',
          "const { urlencoded } = pm.request.body; urlencoded.add({ key: 'c', value: '3 {{x}}' }); urlencoded.upsert({ key: 'a', value: 'đổi' }); urlencoded.remove('b'); urlencoded.add({ key: 'off', value: '1', disabled: true });",
          { mode: 'urlencoded', urlencoded: pairs([['a', '1'], ['b', '2']]) },
        ),
        edit('đổi value', "pm.request.body.urlencoded.one('a').value = 'gán thẳng';", { mode: 'urlencoded', urlencoded: pairs([['a', '1'], ['b', '2']]) }),
        edit('update', "pm.request.body.update({ mode: 'urlencoded', urlencoded: 'x=1&y=2' });", { mode: 'urlencoded', urlencoded: pairs([['a', '1']]) }),
      ],
    },
  },
  {
    name: 'body formdata: add, remove, contentType',
    environment,
    collection: {
      item: [
        edit(
          'từng ô',
          [
            'const { formdata } = pm.request.body;',
            "formdata.add({ key: 'c', value: '3 {{x}}', type: 'text' }); formdata.remove('b'); formdata.add({ key: 'j', value: '{}', type: 'text', contentType: 'application/json' });",
          ],
          { mode: 'formdata', formdata: pairs([['a', '1', { type: 'text' }], ['b', '2', { type: 'text' }]]) },
        ),
      ],
    },
  },
  {
    name: 'file: thêm ô file, đổi file, đổi sang body là file, lấy đường dẫn từ biến',
    files: { 'a.txt': 'nội dung a', 'b.json': '{"b":1}' },
    collection: {
      item: [
        edit('thêm ô file', "pm.request.body.formdata.add({ key: 'f', type: 'file', src: 'a.txt' });", { mode: 'formdata', formdata: pairs([['x', '1', { type: 'text' }]]) }),
        edit('gán cả form', "pm.request.body = { mode: 'formdata', formdata: [{ key: 'f', type: 'file', src: ['a.txt', 'b.json'] }] };"),
        edit('đổi src', "pm.request.body.formdata.one('f').src = 'b.json';", upload('a.txt')),
        edit('src từ biến', "pm.variables.set('file', 'a.txt');", upload('{{file}}')),
        edit('body là file', "pm.request.body = { mode: 'file', file: { src: 'a.txt' } };", undefined, typed),
        edit('đổi file của body', "pm.request.body.file.src = 'b.json';", { mode: 'file', file: { src: 'a.txt' } }, typed),
        edit('file của body từ biến', "pm.variables.set('file', 'b.json');", { mode: 'file', file: { src: '{{file}}' } }, typed),
      ],
    },
  },
  {
    name: 'body graphql: sửa query và variables',
    environment,
    collection: {
      item: [
        edit(
          'graphql',
          "pm.request.body.graphql.query = 'query Q($x: String) { me(x: $x) }'; pm.request.body.graphql.variables = JSON.stringify({ x: '{{x}}' }); pm.request.body.graphql.operationName = 'Q';",
          { mode: 'graphql', graphql: { query: 'query { a }', variables: '{"a":1}' } },
        ),
      ],
    },
  },
  {
    name: 'đổi kiểu body: Content-Type đi theo kiểu mới, trừ khi đã gõ tay',
    environment,
    collection: {
      item: [
        edit('raw sang urlencoded', "pm.request.body.update({ mode: 'urlencoded', urlencoded: [{ key: 'k', value: 'v' }] });", raw('{}', 'json')),
        edit('đã gõ tay', "pm.request.body.update({ mode: 'urlencoded', urlencoded: [{ key: 'k', value: 'v' }] });", raw('{}', 'json'), pairs([['Content-Type', 'application/json']])),
        edit('chỉ đổi mode', "pm.request.body.mode = 'urlencoded';", { mode: 'raw', raw: 'r', urlencoded: pairs([['k', 'v']]) }),
        edit('đổi language', "pm.request.body.options = { raw: { language: 'xml' } };", raw('<a/>', 'json')),
      ],
    },
  },
  {
    name: 'tắt body hay để raw rỗng thì không gửi body, gán undefined thì vẫn gửi',
    collection: {
      item: [
        edit('disabled', 'pm.request.body.disabled = true;', raw('có')),
        edit('raw rỗng', "pm.request.body.raw = '';", raw('có', 'json')),
        edit('undefined', 'pm.request.body = undefined;', raw('có')),
      ],
    },
  },
];
