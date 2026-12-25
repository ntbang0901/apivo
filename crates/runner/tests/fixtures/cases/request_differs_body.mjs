// Những chỗ s1post cố ý khác Postman ở body, tên header và method.
import { setBody } from '../helpers.mjs';

const url = '__BASE__/a';
const f = (key, value, more) => ({ key, value, type: 'text', ...more });
const file = (src, more) => ({ key: 'f', type: 'file', src, ...more });
const post = (body, ...header) => ({ method: 'POST', url, header, body });
const items = (...requests) => ({ item: requests.map((request, at) => ({ name: `${at + 1}`, request })) });
const form = (formdata, ...header) => post({ mode: 'formdata', formdata }, ...header);
const inBody = (at, from, to) => ({ requests }) => { requests[at].body = requests[at].body.replace(from, () => to); };

export default [
  {
    name: 'dấu nháy và xuống dòng trong tên ô, tên file được mã hóa như trình duyệt',
    why: 'Postman gửi nguyên nên header của phần đó bị gãy',
    ours: ({ requests }) => {
      requests[0].body = requests[0].body.replace('name="a"b"', 'name="a%22b"').replace('name="c\r\nd"', 'name="c%0D%0Ad"').replace('filename="e"f.txt"', 'filename="e%22f.txt"');
    },
    files: { 'e"f.txt': 'x' },
    collection: items(form([f('a"b', '1'), f('c\r\nd', '2'), file('e"f.txt')])),
  },
  {
    name: 'không đọc được file thì không gửi',
    why: 'Postman bỏ phần đó rồi vẫn gửi, server nhận thiếu dữ liệu mà không ai biết',
    ours: (expected) => {
      expected.requests = [];
      expected.console = [];
      expected.networkErrors = ['1', '2'].map((name) => ({ item: `0 ${name}`, code: 'không mở được file mat.txt: không có file này' }));
    },
    files: { 'a.txt': 'x' },
    collection: items(form([f('a', '1'), file(['a.txt', 'mat.txt'])]), post({ mode: 'file', file: { src: 'mat.txt' } }, { key: 'Content-Type', value: 'x/y' })),
  },
  {
    name: 'ô có src mà thiếu type là ô file',
    why: 'Postman gửi một ô chữ trống, mất file',
    ours: inBody(0, 'name="f"\r\n\r\n', 'name="f"; filename="a.txt"\r\nContent-Type: text/plain\r\n\r\nnội dung'),
    files: { 'a.txt': 'nội dung' },
    collection: items(form([{ key: 'f', src: 'a.txt' }])),
  },
  {
    name: 'tên file có chữ Latin-1 cũng kèm filename*',
    why: 'Postman chỉ thêm filename* khi tên có chữ ngoài Latin-1',
    ours: inBody(0, 'filename="é.txt"', `filename="é.txt"; filename*=UTF-8''%C3%A9.txt`),
    files: { 'é.txt': 'x' },
    collection: items(form([file('é.txt')])),
  },
  {
    name: 'urlencoded trùng khóa nằm cách nhau giữ đúng thứ tự',
    why: 'Postman gom các khóa trùng lại một chỗ',
    ours: ({ requests }) => setBody(requests[0], 'a=1&b=2&a=3'),
    collection: items(post({ mode: 'urlencoded', urlencoded: [f('a', '1'), f('b', '2'), f('a', '3')] })),
  },
  {
    name: 'header trùng tên nằm cách nhau giữ đúng thứ tự',
    why: 'Postman gom các header trùng tên lại một chỗ',
    ours: ({ requests: [{ headers }] }) => { [headers[1], headers[2]] = [headers[2], headers[1]]; },
    collection: items({ method: 'GET', url, header: [f('X-A', '1'), f('X-B', '2'), f('X-A', '3')] }),
  },
  {
    name: 'header có value null gửi giá trị trống',
    why: 'Postman gửi chữ "null"',
    ours: ({ requests }) => { requests[0].headers[0][1] = ''; },
    collection: items({ method: 'GET', url, header: [f('X-A', null)] }),
  },
  {
    name: 'khoảng trắng quanh tên header và method được bỏ',
    why: 'Postman báo ERR_INVALID_HTTP_TOKEN mà không nói sai ở đâu',
    ours: (expected) => {
      const [first] = expected.requests;
      expected.requests.push(structuredClone(first), structuredClone(first));
      expected.networkErrors = [];
    },
    collection: items(...[['POST', 'X-A'], ['POST', ' X-A '], [' POST ', 'X-A']].map(([method, name]) => ({ method, url, header: [f(name, '1')] }))),
  },
  {
    name: 'form-data giữ kiểu multipart đã gõ',
    why: 'Postman đổi multipart/mixed thành multipart/form-data',
    ours: ({ requests }) => { requests[0].headers[0][1] = 'multipart/mixed; boundary=__BOUNDARY__'; },
    collection: items(form([f('a', '1')], { key: 'Content-Type', value: 'multipart/mixed' })),
  },
  {
    name: 'graphql bỏ operationName trống và variables chỉ có khoảng trắng',
    why: 'Postman gửi operationName rỗng làm server báo không tìm thấy thao tác, còn variables thành JSON hỏng',
    ours: ({ requests }) => requests.forEach((request) => setBody(request, '{"query":"{a}"}')),
    collection: items(...[{ operationName: '' }, { operationName: null }, { variables: ' \n' }, { variables: null }].map((more) => post({ mode: 'graphql', graphql: { query: '{a}', ...more } }))),
  },
];
