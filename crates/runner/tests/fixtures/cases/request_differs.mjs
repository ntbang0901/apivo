// Những chỗ s1post cố ý khác Postman ở biến, URL và header. Phần body nằm ở request_differs_body.
import { script, setBody } from '../helpers.mjs';

const B = '__BASE__';
const h = (key, value, more) => ({ key, value, ...more });
const raw = (text) => ({ method: 'POST', url: `${B}/a`, body: { mode: 'raw', raw: text } });
const items = (...requests) => ({ item: requests.map((request, at) => ({ name: `${at + 1}`, request })) });
// "__BASE__" luôn là cả địa chỉ, nên script phải tách riêng cổng ra biến port.
const port = script('prerequest', "pm.environment.set('port', pm.environment.get('base').split(':')[2]);");
const headerOf = (request, name) => request.headers.find(([key]) => key === name);
// Request đầu là bản viết sẵn đúng thứ mà các request sau phải gửi ra. Postman không gửi được các request sau.
const repeatFirst = (times) => (expected) => {
  for (let at = 0; at < times; at += 1) expected.requests.push(structuredClone(expected.requests[0]));
  expected.networkErrors = [];
};

export default [
  {
    name: 'biến trong method được thay',
    why: 'Postman gửi nguyên {{m}} làm method nên luôn hỏng',
    ours: repeatFirst(1),
    environment: { m: 'put' },
    collection: items({ method: 'PUT', url: `${B}/a` }, { method: '{{m}}', url: `${B}/a` }),
  },
  {
    name: 'biến collection có type: request ghép đúng chữ ghi trong file, script vẫn đọc giá trị đã đổi kiểu',
    why: 'Postman đổi kiểu mỗi lần đọc: "007" thành 7, "1.50" thành 1.5, "false" thành true, "[1, 2]" thành 1,2',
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
    name: 'set có kiểu lưu đúng giá trị đọc ra',
    why: 'Postman đọc ra 5 và true nhưng lưu "5" và "false", nên request sau ghép ra giá trị khác script vừa thấy',
    ours: ({ requests, environment }) => {
      setBody(requests[0], '5 true');
      environment[0].value = 5;
      environment[1].value = true;
    },
    collection: {
      item: [{
        name: 'A',
        event: [script('prerequest', "pm.environment.set('n', '5', 'number'); pm.environment.set('b', 'false', 'boolean'); console.log(pm.environment.get('n'), pm.environment.get('b'));")],
        request: raw('{{n}} {{b}}'),
      }],
    },
  },
  {
    name: 'biến collection chỉ có id thì id là tên',
    why: 'Postman bỏ qua biến này và gửi nguyên {{x}}',
    ours: ({ requests, collection }) => {
      setBody(requests[0], '1');
      collection[0] = { key: 'x', value: '1' };
    },
    collection: { variable: [{ id: 'x', value: '1' }], ...items(raw('{{x}}')) },
  },
  {
    name: 'mật khẩu trong biến có / ? # hay gạch chéo ngược',
    why: 'Postman hiểu phần sau các ký tự đó không còn là mật khẩu, nên nối sai chỗ',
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
    name: 'mật khẩu trong biến có @ hay :',
    environment: { base: B, pass: 'a@b:c' },
    collection: { event: [port], ...items('http://u:{{pass}}@127.0.0.1:{{port}}/a') },
  },
  {
    name: 'header tự thêm: tên chương trình khác, không có Postman-Token',
    why: 'Postman-Token chỉ để theo dõi trong hệ thống của Postman',
    ours: ({ console }) => { console[0] = ['log', 's1post', 'User-Agent Accept Cache-Control Host Accept-Encoding Connection']; },
    collection: { item: [{ name: 'A', event: [script('test', "const { headers } = pm.response.json(); console.log(headers[0][1].split('/')[0], headers.map(([name]) => name).join(' '));")], request: `${B}/a` }] },
  },
  {
    name: 'hai header khác nhau mỗi chữ hoa chữ thường thì gửi cả hai',
    why: 'Postman bỏ cái đầu mà không báo',
    ours: ({ requests }) => { requests[0].headers.unshift(['X-A', '1']); },
    collection: items({ method: 'GET', url: `${B}/a`, header: [h('X-A', '1'), h('x-a', '2')] }),
  },
  {
    name: 'giá trị header có chữ ngoài ASCII gửi dạng UTF-8',
    why: 'Postman gửi mỗi chữ Latin-1 thành một byte, còn chữ như Đ hay emoji thì báo lỗi',
    ours: (expected) => {
      headerOf(expected.requests[0], 'X-A')[1] = 'cà phê';
      expected.requests.push(structuredClone(expected.requests[0]));
      headerOf(expected.requests[1], 'X-A')[1] = 'Đường 😀';
      expected.networkErrors = [];
    },
    collection: items(...['cà phê', 'Đường 😀'].map((value) => ({ method: 'GET', url: `${B}/a`, header: [h('X-A', value)] }))),
  },
  {
    name: 'máy chủ, cổng hay giao thức còn {{biến}} thì báo ngay tên biến',
    why: 'Postman thử nối rồi mới báo lỗi DNS hoặc lỗi cổng, không cho biết thiếu biến nào',
    ours: ({ networkErrors }) => {
      ['tên máy chủ', 'cổng', 'giao thức'].forEach((part, at) => { networkErrors[at].code = `URL không hợp lệ: ${part} dùng biến chưa có giá trị: {{thieu}}`; });
    },
    collection: items('{{thieu}}/a', 'http://127.0.0.1:{{thieu}}/a', '{{thieu}}://127.0.0.1/a'),
  },
  {
    name: 'URL object chỉ có raw thì đọc từ raw',
    why: 'Postman gửi URL trống nên luôn hỏng',
    ours: repeatFirst(1),
    collection: items(`${B}/a/7?q=1`, { method: 'GET', url: { raw: `${B}/a/:id?q=1`, variable: [h('id', '7')] } }),
  },
  {
    name: 'xuống dòng thừa ở cuối biến địa chỉ được bỏ',
    why: 'Postman để dấu xuống dòng lọt vào header Host nên báo ERR_INVALID_CHAR',
    ours: repeatFirst(1),
    environment: { base: `${B}\n` },
    collection: items(`${B}/a`, '{{base}}/a'),
  },
  {
    name: 'đoạn path dạng {type, value}',
    why: 'Postman ghép thành [object Object]',
    ours: ({ requests }) => { requests[0].line = 'GET /x/7 HTTP/1.1'; },
    environment: { base: B },
    collection: items({ method: 'GET', url: { host: ['{{base}}'], path: [{ type: 'string', value: 'x' }, { type: 'any', value: ':id' }], variable: [h('id', '7')] } }),
  },
  {
    name: 'giá trị query và biến path là số, true hay object vẫn được ghép vào',
    why: 'Postman bỏ giá trị query, còn biến path thì gửi nguyên :tên',
    ours: ({ requests }) => { requests[0].line = 'GET /5/true?n=5&z=0&t=false&o={%22a%22:1} HTTP/1.1'; },
    environment: { base: B },
    collection: items({ method: 'GET', url: { host: ['{{base}}'], path: [':n', ':t'], variable: [h('n', 5), h('t', true)], query: [h('n', 5), h('z', 0), h('t', false), h('o', { a: 1 })] } }),
  },
  {
    name: 'tắt mã hóa URL mà còn dấu cách, tab, chữ có dấu',
    why: 'Postman báo lỗi khi còn dấu cách hay chữ như đ, còn chữ Latin-1 như à thì gửi thành một byte',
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
    name: 'cổng viết 0 ở đầu thì bỏ số 0',
    why: 'Postman chép nguyên vào header Host',
    ours: ({ requests }) => { headerOf(requests[0], 'Host')[1] = '127.0.0.1:4242'; },
    environment: { base: B },
    collection: { event: [port], ...items('http://127.0.0.1:0{{port}}/a') },
  },
  {
    name: 'tự gõ Transfer-Encoding: chunked thì không gửi Content-Length',
    why: 'RFC 9112 cấm gửi cả hai, một số server từ chối',
    ours: ({ requests }) => { requests[0].headers = requests[0].headers.filter(([name]) => name !== 'Content-Length'); },
    collection: items({ ...raw('xin chào'), header: [h('Transfer-Encoding', 'chunked')] }),
  },
];
