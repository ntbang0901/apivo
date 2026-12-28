// Places s1post deliberately differs from the reference in bodies, header names and methods.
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
    name: 'quotes and newlines in field and file names are escaped as browsers do',
    why: 'Postman sends them raw, breaking that part\'s headers',
    ours: ({ requests }) => {
      requests[0].body = requests[0].body.replace('name="a"b"', 'name="a%22b"').replace('name="c\r\nd"', 'name="c%0D%0Ad"').replace('filename="e"f.txt"', 'filename="e%22f.txt"');
    },
    files: { 'e"f.txt': 'x' },
    collection: items(form([f('a"b', '1'), f('c\r\nd', '2'), file('e"f.txt')])),
  },
  {
    name: 'an unreadable file means no send',
    why: 'Postman drops that part and sends anyway, so data goes missing unnoticed',
    ours: (expected) => {
      expected.requests = [];
      expected.console = [];
      expected.networkErrors = ['1', '2'].map((name) => ({ item: `0 ${name}`, code: 'could not open file mat.txt: no such file' }));
    },
    files: { 'a.txt': 'x' },
    collection: items(form([f('a', '1'), file(['a.txt', 'mat.txt'])]), post({ mode: 'file', file: { src: 'mat.txt' } }, { key: 'Content-Type', value: 'x/y' })),
  },
  {
    name: 'a field with src but no type is a file field',
    why: 'Postman sends an empty text field and loses the file',
    ours: inBody(0, 'name="f"\r\n\r\n', 'name="f"; filename="a.txt"\r\nContent-Type: text/plain\r\n\r\nnội dung'),
    files: { 'a.txt': 'nội dung' },
    collection: items(form([{ key: 'f', src: 'a.txt' }])),
  },
  {
    name: 'Latin-1 file names also get filename*',
    why: 'Postman only adds filename* for names beyond Latin-1',
    ours: inBody(0, 'filename="é.txt"', `filename="é.txt"; filename*=UTF-8''%C3%A9.txt`),
    files: { 'é.txt': 'x' },
    collection: items(form([file('é.txt')])),
  },
  {
    name: 'repeated urlencoded keys apart keep their order',
    why: 'Postman groups repeated keys together',
    ours: ({ requests }) => setBody(requests[0], 'a=1&b=2&a=3'),
    collection: items(post({ mode: 'urlencoded', urlencoded: [f('a', '1'), f('b', '2'), f('a', '3')] })),
  },
  {
    name: 'repeated headers apart keep their order',
    why: 'Postman groups same-named headers together',
    ours: ({ requests: [{ headers }] }) => { [headers[1], headers[2]] = [headers[2], headers[1]]; },
    collection: items({ method: 'GET', url, header: [f('X-A', '1'), f('X-B', '2'), f('X-A', '3')] }),
  },
  {
    name: 'a header with null value sends an empty value',
    why: 'Postman sends the text "null"',
    ours: ({ requests }) => { requests[0].headers[0][1] = ''; },
    collection: items({ method: 'GET', url, header: [f('X-A', null)] }),
  },
  {
    name: 'whitespace around header names and method is trimmed',
    why: 'Postman reports ERR_INVALID_HTTP_TOKEN without saying where',
    ours: (expected) => {
      const [first] = expected.requests;
      expected.requests.push(structuredClone(first), structuredClone(first));
      expected.networkErrors = [];
    },
    collection: items(...[['POST', 'X-A'], ['POST', ' X-A '], [' POST ', 'X-A']].map(([method, name]) => ({ method, url, header: [f(name, '1')] }))),
  },
  {
    name: 'form-data keeps the typed multipart type',
    why: 'Postman turns multipart/mixed into multipart/form-data',
    ours: ({ requests }) => { requests[0].headers[0][1] = 'multipart/mixed; boundary=__BOUNDARY__'; },
    collection: items(form([f('a', '1')], { key: 'Content-Type', value: 'multipart/mixed' })),
  },
  {
    name: 'graphql drops an empty operationName and whitespace-only variables',
    why: 'Postman sends an empty operationName, so the server finds no operation, and variables as broken JSON',
    ours: ({ requests }) => requests.forEach((request) => setBody(request, '{"query":"{a}"}')),
    collection: items(...[{ operationName: '' }, { operationName: null }, { variables: ' \n' }, { variables: null }].map((more) => post({ mode: 'graphql', graphql: { query: '{a}', ...more } }))),
  },
];
