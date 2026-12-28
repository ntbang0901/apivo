// Raw bodies: Content-Type by language, comments in JSON, variables and every byte of the text.
const url = '__BASE__/a';
const raw = (text, language, options = { raw: { language } }) => ({ mode: 'raw', raw: text, ...(language !== undefined && { options }) });
const type = (value, more) => ({ key: 'Content-Type', value, ...more });
const post = (...requests) => ({ item: requests.map(([body, ...header], at) => ({ name: `${at + 1}`, request: { method: 'POST', url, header, body } })) });

export default [
  {
    name: 'Content-Type by the chosen language',
    collection: post(...['text', 'json', 'xml', 'html', 'javascript', 'yaml', 'JSON', ''].map((language) => [raw('{"a":1}', language)])),
  },
  {
    name: 'no language, empty or null options',
    collection: post([raw('{"a":1}')], [raw('x', null)], [raw('x', null, {})], [raw('x', null, { raw: {} })], [raw('x', null, null)]),
  },
  {
    name: 'a typed Content-Type beats the language, a disabled row does not count',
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
    name: 'raw text is kept byte for byte: CRLF, BOM, Vietnamese, emoji',
    collection: post([raw('a\r\nb\nc\rd\t', 'text')], [raw('\ufeffx')], [raw('a\u0000b')], [raw('Đường phố 😀 \u00e9 e\u0301')], [raw('{"a":  1.50,\r\n\t"a":2}', 'json')]),
  },
  {
    name: 'raw empty, null, missing, whitespace only, empty variable',
    environment: { empty: '' },
    collection: post([raw('', 'json')], [{ mode: 'raw', raw: null }], [{ mode: 'raw' }], [raw('  ', 'json')], [raw('\n')], [raw('{{empty}}', 'json')]),
  },
  {
    name: 'raw as object or array is sent as JSON',
    collection: post([raw({ a: 1, b: [true, null] }, 'json')], [raw([1, 'x'])]),
  },
  {
    name: 'variables in raw: quoted, unquoted, undeclared, containing $&',
    environment: { n: 7, text: 'a "b"\n$& $1 $$', json: '{"x": [1]}' },
    collection: post([raw('{"n": {{n}}, "t": "{{text}}", "j": {{json}}, "x": {{none}}, "k{{n}}": {}}', 'json')]),
  },
  {
    name: 'comments are stripped when the language is json',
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
    name: 'a typed Content-Type does not stop comment stripping',
    collection: post([raw('{"a":1 /*c*/}', 'json'), type('text/plain')], [raw('{"a":1 /*c*/}', 'json'), type('application/vnd.api+json')]),
  },
  {
    name: 'comments are kept when it is not JSON',
    collection: post([raw('{"a":1} // c', 'text')], [raw('{"a":1} // c', 'javascript')], [raw('{"a":1} // c')], [raw('{"a":1} // c', 'text'), type('application/json')]),
  },
];
