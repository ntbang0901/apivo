// Body raw: Content-Type theo language, chú thích trong JSON, biến và từng byte của chữ.
const url = '__BASE__/a';
const raw = (text, language, options = { raw: { language } }) => ({ mode: 'raw', raw: text, ...(language !== undefined && { options }) });
const type = (value, more) => ({ key: 'Content-Type', value, ...more });
const post = (...requests) => ({ item: requests.map(([body, ...header], at) => ({ name: `${at + 1}`, request: { method: 'POST', url, header, body } })) });

export default [
  {
    name: 'Content-Type theo language đã chọn',
    collection: post(...['text', 'json', 'xml', 'html', 'javascript', 'yaml', 'JSON', ''].map((language) => [raw('{"a":1}', language)])),
  },
  {
    name: 'không có language, options trống hoặc null',
    collection: post([raw('{"a":1}')], [raw('x', null)], [raw('x', null, {})], [raw('x', null, { raw: {} })], [raw('x', null, null)]),
  },
  {
    name: 'Content-Type gõ tay thắng language, dòng tắt thì không tính',
    environment: { type: 'a/b', empty: '' },
    collection: post(
      [raw('{"a":1}', 'json'), type('application/vnd.api+json; charset=utf-8')],
      [raw('{"a":1}', 'json'), { key: 'content-type', value: 'text/x' }],
      [raw('{"a":1}', 'json'), type('')],
      [raw('x'), type('')],
      [raw('{"a":1}', 'json'), type('a/b', { disabled: true })],
      [raw('x', 'json'), type('a/b'), type('c/d')],
      [raw('x', 'text'), type('{{type}}')],
      [raw('x', 'text'), type('{{empty}}')],
    ),
  },
  {
    name: 'chữ trong raw giữ nguyên từng byte: CRLF, BOM, tiếng Việt, emoji',
    collection: post([raw('a\r\nb\nc\rd\t', 'text')], [raw('\ufeffx')], [raw('a\u0000b')], [raw('Đường phố 😀 \u00e9 e\u0301')], [raw('{"a":  1.50,\r\n\t"a":2}', 'json')]),
  },
  {
    name: 'raw trống, null, thiếu, chỉ có khoảng trắng, biến rỗng',
    environment: { empty: '' },
    collection: post([raw('', 'json')], [{ mode: 'raw', raw: null }], [{ mode: 'raw' }], [raw('  ', 'json')], [raw('\n')], [raw('{{empty}}', 'json')]),
  },
  {
    name: 'raw là object hay mảng thì gửi dạng JSON',
    collection: post([raw({ a: 1, b: [true, null] }, 'json')], [raw([1, 'x'])]),
  },
  {
    name: 'biến trong raw: có nháy, không nháy, chưa khai báo, chứa $&',
    environment: { n: 7, text: 'a "b"\n$& $1 $$', json: '{"x": [1]}' },
    collection: post([raw('{"n": {{n}}, "t": "{{text}}", "j": {{json}}, "x": {{none}}, "k{{n}}": {}}', 'json')]),
  },
  {
    name: 'bỏ chú thích khi language là json',
    environment: { v: '1 // c\n', w: 'x // c', cut: 'x\n"b":2' },
    collection: post(
      ...[
        '{\n  "a": 1, // ghi chú\n  "b": 2\n}',
        '{ /* x */ "a": /* y\n z */ 1 }',
        '{"u":"http://x.y//z","c":"/* k */","q":"\\"//x"} // c',
        "{'u':'http://x'}",
        '{"a":1, // c\r\n"b":2}\r\n',
        '{"a": {{v}}, "b": "{{w}}" }',
        '{"a":1 // {{cut}}\n}',
        'http://x.y/z',
        '{"a":1,} # c',
        '{"a":1, // c\n}',
      ].map((text) => [raw(text, 'json')]),
    ),
  },
  {
    name: 'Content-Type gõ tay không làm mất việc bỏ chú thích',
    collection: post([raw('{"a":1 /*c*/}', 'json'), type('text/plain')], [raw('{"a":1 /*c*/}', 'json'), type('application/vnd.api+json')]),
  },
  {
    name: 'giữ chú thích khi không phải JSON',
    collection: post([raw('{"a":1} // c', 'text')], [raw('{"a":1} // c', 'javascript')], [raw('{"a":1} // c')], [raw('{"a":1} // c', 'text'), type('application/json')]),
  },
];
