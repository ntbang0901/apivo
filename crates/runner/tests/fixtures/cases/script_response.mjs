// pm.response với response thật trên dây: mã, lý do, cỡ, body rỗng, JSON sai, nhị phân, bảng mã khác UTF-8, và khi hỏng mạng.
import { script } from '../helpers.mjs';

const type = (value) => ({ headers: [['Content-Type', value]] });
const bytes = (...list) => ({ bodyBase64: Buffer.from(list).toString('base64') });
const label = 'console.log(pm.info.requestName);';
/** Mỗi câu trả lời là một request, cùng chạy một đoạn script. */
const each = (code, replies) => ({
  collection: {
    event: [script('test', label, ...[code].flat())],
    item: Object.keys(replies).map((name, at) => ({ name, request: `__BASE__/${at}` })),
  },
  replies: Object.fromEntries(Object.values(replies).map((reply, at) => [`/${at}`, reply])),
});
const overview = [
  'const { response } = pm;',
  'console.log(response.code, response.status, response.reason(), typeof response.responseTime, response.responseSize, response.size());',
  "console.log(response.headers.count(), response.headers.get('content-type'), JSON.stringify(response.text()));",
  'try { console.log(response.json()); } catch (error) { console.log(error.name, error.message); }',
  'console.log(responseCode.code, responseCode.name, responseBody === response.text(), typeof responseTime);',
];

export default [
  {
    name: 'JSON tiếng Việt, body rỗng, 204, JSON sai, HTML thay cho JSON, số lớn, BOM',
    ...each(overview, {
      'tiếng Việt': { ...type('application/json; charset=utf-8'), body: '{"tên":"Đỗ Thị Ổ","n":1.50,"list":[1,null,true]}' },
      rỗng: { ...type('application/json'), body: '' },
      204: { status: 204, reason: 'No Content' },
      'JSON sai': { ...type('application/json'), body: '{"a":1,}' },
      HTML: { status: 502, reason: 'Bad Gateway', ...type('text/html'), body: '<html><body>Lỗi</body></html>' },
      'số lớn, khóa trùng, chữ thoát': { ...type('application/json'), body: '{"id":12345678901234567890,"a":1,"a":2,"u":"\\u1ED5","e":1e3,"am":-0}' },
      BOM: { ...type('application/json'), body: '\ufeff{"a":1}' },
      'chỉ một giá trị': { ...type('application/json'), body: '"chữ"' },
      'không có Content-Type': { headers: [], body: 'trần' },
    }),
  },
  {
    name: 'body không phải UTF-8 đọc theo charset, không khai thì đọc như UTF-8',
    ...each('console.log(pm.response.text(), pm.response.size().body, pm.response.dataURI());', {
      'windows-1258': { ...type('text/plain; charset=windows-1258'), ...bytes(0x54, 0x69, 0xea, 0x6e, 0x67, 0xf0, 0xf5) },
      'ISO-8859-1': { ...type('text/plain; charset=ISO-8859-1'), ...bytes(0x63, 0x61, 0x66, 0xe9) },
      shift_jis: { ...type('text/html; charset="shift_jis"'), ...bytes(0x93, 0xfa, 0x96, 0x7b) },
      'không khai': { ...type('text/plain'), ...bytes(0x63, 0x61, 0x66, 0xe9) },
      PNG: { ...type('image/png'), ...bytes(0x89, 0x50, 0x4e, 0x47, 0, 1, 2, 255, 254) },
    }),
  },
  {
    name: 'body UTF-16 có BOM đọc ra chữ đúng',
    why: 'Postman đọc như UTF-8 nên ra ký tự hỏng',
    ours: ({ console }) => {
      console[1][1] = 'aổ';
    },
    ...each('console.log(pm.response.text());', { 'utf-16le': { ...type('text/plain'), ...bytes(0xff, 0xfe, 0x61, 0, 0xd5, 0x1e) } }),
  },
  {
    name: 'header lặp lại, tìm không phân biệt hoa thường',
    ...each(
      [
        'const { headers } = pm.response;',
        "console.log(headers.get('X-A'), headers.has('x-a'), headers.one('x-a').value, headers.all().map(({ key, value }) => key + '=' + value).join());",
        "console.log(postman.getResponseHeader('X-B'), responseHeaders['X-B'], headers.toObject());",
      ],
      { a: { headers: [['X-A', '1'], ['x-a', '2'], ['X-B', 'b'], ['Set-Cookie', 'm=1'], ['Set-Cookie', 'n=2']], body: 'x' } },
    ),
  },
  {
    name: 'server không gửi lý do thì script vẫn thấy tên của mã',
    ...each("console.log(pm.response.status, pm.response.reason(), responseCode.name); pm.test('200', () => pm.response.to.be.ok);", {
      200: { status: 200, reason: '' },
      201: { status: 201, reason: '' },
      404: { status: 404, reason: '' },
    }),
  },
  {
    name: 'contentInfo của chữ và JSON',
    ...each('console.log(pm.response.contentInfo());', {
      json: { ...type('application/json; charset=utf-8'), body: '{}' },
      html: { ...type('TEXT/HTML; Charset="UTF-8"'), body: '' },
      xml: { ...type('text/xml'), body: '' },
      csv: { headers: [['Content-Type', 'text/csv'], ['Content-Disposition', 'attachment; filename="bao cao.csv"']], body: 'a,b' },
      'không có': { headers: [], body: 'x' },
    }),
  },
  {
    name: 'hỏng mạng: pm.response có nhưng rỗng, đọc body thì script lỗi, test trước đó vẫn tính',
    newman: 'Newman 6.2.3 không cho khai báo lại data',
    collection: {
      item: [
        {
          name: 'a',
          event: [
            script(
              'test',
              'console.log(typeof pm.response, typeof pm.response.code, typeof responseCode, typeof responseBody, pm.cookies.toObject());',
              "pm.test('vẫn chạy', () => {});",
              "pm.test('mã', () => pm.response.to.have.status(200));",
              'const data = pm.response.json();',
              "pm.test('không tới đây', () => {});",
            ),
          ],
          request: 'http://127.0.0.1:1/a',
        },
        { name: 'b', event: [script('test', "pm.test('b', () => pm.response.to.have.status(200));")], request: '__BASE__/b' },
      ],
    },
  },
  {
    name: 'cỡ của response cho HEAD không tính body',
    collection: { item: ['HEAD', 'GET'].map((method) => ({ name: method, event: [script('test', 'console.log(pm.response.size(), pm.response.responseSize);')], request: { method, url: '__BASE__/a' } })) },
    replies: { '/a': { body: '0123456789' } },
  },
];
