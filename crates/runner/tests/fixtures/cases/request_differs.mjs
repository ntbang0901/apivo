// Places s1post deliberately differs from the reference in variables, URLs and headers. Bodies are in request_differs_body.
import { script, setBody } from '../helpers.mjs';

const B = '__BASE__';
const h = (key, value, more) => ({ key, value, ...more });
const raw = (text) => ({ method: 'POST', url: `${B}/a`, body: { mode: 'raw', raw: text } });
const items = (...requests) => ({ item: requests.map((request, at) => ({ name: `${at + 1}`, request })) });
// "__BASE__" is always the whole address, so a script must split the port into a port variable.
const port = script('prerequest', "pm.environment.set('port', pm.environment.get('base').split(':')[2]);");
const headerOf = (request, name) => request.headers.find(([key]) => key === name);
// The first request is a hand-written copy of what the later ones must send. The reference cannot send the later ones.
const repeatFirst = (times) => (expected) => {
  for (let at = 0; at < times; at += 1) expected.requests.push(structuredClone(expected.requests[0]));
  expected.networkErrors = [];
};

export default [
  {
    name: 'variables in the method are replaced',
    why: 'Postman sends {{m}} as the method so it always fails',
    ours: repeatFirst(1),
    environment: { m: 'put' },
    collection: items({ method: 'PUT', url: `${B}/a` }, { method: '{{m}}', url: `${B}/a` }),
  },
  {
    name: 'typed collection variables: the request uses the file\'s text, scripts read the converted value',
    why: 'Postman converts on every read: "007" to 7, "1.50" to 1.5, "false" to true, "[1, 2]" to 1,2',
    ours: ({ requests, collection }) => {
      setBody(requests[0], '007 1.50 false [1, 2]');
      ['007', '1.50', 'false'].forEach((value, at) => { collection[at].value = value; });
    },
    collection: {
      variable: [h('n', '007', { type: 'number' }), h('f', '1.50', { type: 'number' }), h('b', 'false', { type: 'boolean' }), h('l', '[1, 2]', { type: 'array' })],
      event: [script('prerequest', "console.log(['n', 'f', 'b', 'l'].map((key) => pm.collectionVariables.get(key)));")],
      ...items(raw('{{n}} {{f}} {{b}} {{l}}')),
    },
  },
  {
    name: 'a collection variable with only an id uses it as name',
    why: 'Postman ignores this variable and sends {{x}} as is',
    ours: ({ requests, collection }) => {
      setBody(requests[0], '1');
      collection[0] = { key: 'x', value: '1' };
    },
    collection: { variable: [{ id: 'x', value: '1' }], ...items(raw('{{x}}')) },
  },
  {
    name: 'a password in a variable containing / ? # or backslashes',
    why: 'Postman reads what follows those characters as not part of the password and connects to the wrong place',
    ours: (expected) => {
      expected.networkErrors = [];
      const [slash] = expected.requests;
      const pass = ['a/b', 'a?b', 'a#b', 'a\\b'];
      expected.requests = pass.map((value) => {
        const request = structuredClone(slash);
        headerOf(request, 'Authorization')[1] = `Basic ${btoa(`u:${value}`)}`;
        return request;
      });
      expected.requests.unshift(slash);
    },
    environment: { base: B, slash: 'a/b', question: 'a?b', hash: 'a#b', back: 'a\\b' },
    collection: { event: [port], ...items(...['a%2Fb', '{{slash}}', '{{question}}', '{{hash}}', '{{back}}'].map((pass) => `http://u:${pass}@127.0.0.1:{{port}}/a`)) },
  },
  {
    name: 'a password in a variable containing @ or :',
    environment: { base: B, pass: 'a@b:c' },
    collection: { event: [port], ...items('http://u:{{pass}}@127.0.0.1:{{port}}/a') },
  },
  {
    name: 'added headers: a different program name, no Postman-Token',
    why: 'Postman-Token only serves tracking inside Postman\'s systems',
    ours: ({ console }) => { console[0] = ['log', 's1post', 'User-Agent Accept Cache-Control Host Accept-Encoding Connection']; },
    collection: { item: [{ name: 'A', event: [script('test', "const { headers } = pm.response.json(); console.log(headers[0][1].split('/')[0], headers.map(([name]) => name).join(' '));")], request: `${B}/a` }] },
  },
  {
    name: 'two headers differing only in case are both sent',
    why: 'Postman drops the first without saying',
    ours: ({ requests }) => { requests[0].headers.unshift(['X-A', '1']); },
    collection: items({ method: 'GET', url: `${B}/a`, header: [h('X-A', '1'), h('x-a', '2')] }),
  },
  {
    name: 'non-ASCII header values are sent as UTF-8',
    why: 'Postman sends each Latin-1 character as one byte, and fails on characters such as Đ or emoji',
    ours: (expected) => {
      headerOf(expected.requests[0], 'X-A')[1] = 'cà phê';
      expected.requests.push(structuredClone(expected.requests[0]));
      headerOf(expected.requests[1], 'X-A')[1] = 'Đường 😀';
      expected.networkErrors = [];
    },
    collection: items(...['cà phê', 'Đường 😀'].map((value) => ({ method: 'GET', url: `${B}/a`, header: [h('X-A', value)] }))),
  },
  {
    name: 'a host, port or protocol still holding {{variable}} reports the variable name at once',
    why: 'Postman tries to connect before reporting a DNS or port error, without saying which variable is missing',
    ours: ({ networkErrors }) => {
      ['tên máy chủ', 'cổng', 'giao thức'].forEach((part, at) => { networkErrors[at].code = `URL không hợp lệ: ${part} dùng biến chưa có giá trị: {{thieu}}`; });
    },
    collection: items('{{thieu}}/a', 'http://127.0.0.1:{{thieu}}/a', '{{thieu}}://127.0.0.1/a'),
  },
  {
    name: 'a URL object with only raw is read from raw',
    why: 'Postman sends an empty URL so it always fails',
    ours: repeatFirst(1),
    collection: items(`${B}/a/7?q=1`, { method: 'GET', url: { raw: `${B}/a/:id?q=1`, variable: [h('id', '7')] } }),
  },
  {
    name: 'a trailing newline in an address variable is dropped',
    why: 'Postman lets the newline into the Host header and reports ERR_INVALID_CHAR',
    ours: repeatFirst(1),
    environment: { base: `${B}\n` },
    collection: items(`${B}/a`, '{{base}}/a'),
  },
  {
    name: 'path segments in {type, value} form',
    why: 'Postman writes [object Object]',
    ours: ({ requests }) => { requests[0].line = 'GET /x/7 HTTP/1.1'; },
    environment: { base: B },
    collection: items({ method: 'GET', url: { host: ['{{base}}'], path: [{ type: 'string', value: 'x' }, { type: 'any', value: ':id' }], variable: [h('id', '7')] } }),
  },
  {
    name: 'numeric, true or object query and path values are still inserted',
    why: 'Postman drops the query value and sends path variables as :name',
    ours: ({ requests }) => { requests[0].line = 'GET /5/true?n=5&z=0&t=false&o={%22a%22:1} HTTP/1.1'; },
    environment: { base: B },
    collection: items({ method: 'GET', url: { host: ['{{base}}'], path: [':n', ':t'], variable: [h('n', 5), h('t', true)], query: [h('n', 5), h('z', 0), h('t', false), h('o', { a: 1 })] } }),
  },
  {
    name: 'URL encoding off with spaces, tabs or accented text left',
    why: 'Postman errors on spaces or characters like đ, but sends Latin-1 ones like à as one byte',
    ours: (expected) => {
      const [latin] = expected.requests;
      latin.line = 'GET /à?q=à HTTP/1.1';
      expected.requests = ['GET /a%20b?q=c%20d HTTP/1.1', 'GET /a%09b HTTP/1.1', 'GET /đ?q=😀 HTTP/1.1'].map((line) => ({ ...structuredClone(latin), line }));
      expected.requests.push(latin);
      expected.networkErrors = [];
    },
    collection: { protocolProfileBehavior: { disableUrlEncoding: true }, ...items(...['a b?q=c d', 'a\tb', 'đ?q=😀', 'à?q=à'].map((path) => `${B}/${path}`)) },
  },
  {
    name: 'leading zeros in a port are dropped',
    why: 'Postman copies it into the Host header',
    ours: ({ requests }) => { headerOf(requests[0], 'Host')[1] = '127.0.0.1:4242'; },
    environment: { base: B },
    collection: { event: [port], ...items('http://127.0.0.1:0{{port}}/a') },
  },
  {
    name: 'a typed Transfer-Encoding: chunked suppresses Content-Length',
    why: 'RFC 9112 forbids sending both, and some servers reject it',
    ours: ({ requests }) => { requests[0].headers = requests[0].headers.filter(([name]) => name !== 'Content-Length'); },
    collection: items({ ...raw('xin chào'), header: [h('Transfer-Encoding', 'chunked')] }),
  },
];
