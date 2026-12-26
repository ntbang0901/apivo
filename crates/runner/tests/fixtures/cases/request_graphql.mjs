// Body GraphQL được ghép thành JSON thế nào.
const url = '__BASE__/a';
const send = (...list) => ({ item: list.map(([graphql, ...header], at) => ({ name: `${at + 1}`, request: { method: 'POST', url, header, body: { mode: 'graphql', graphql } } })) });
const vars = (...list) => send(...list.map((variables) => [{ query: '{a}', variables }]));

export default [
  {
    name: 'query và variables gõ tay, giữ nguyên định dạng của variables',
    collection: send([{ query: 'query Q($a: Int) {\n  x(a: $a) { id }\n}', variables: '{\n\t"a": 1.0,\n\t"b": [1,  2]\n}' }], [{ query: '{ tìm(t: "Đỗ 😀 \u2028 \u0007 \\/") }', variables: '{"t": "Đỗ 😀"}' }]),
  },
  { name: 'variables trống, {}, thiếu, là object', collection: vars('', '{}', undefined, {}, { x: 1, y: [1.5, 'a'] }) },
  { name: 'variables sai JSON vẫn gửi nguyên', collection: vars('{x: 1', 'abc', '{"x": 1 // c\n}', 'null') },
  {
    name: 'biến trong query và variables',
    environment: { text: 'a"b\nc', n: 7, json: '{"x":1}', empty: '' },
    collection: send(
      [{ query: '{ x(id: "{{text}}", n: {{n}}, y: {{none}}) }', variables: '{"x": "{{text}}", "n": {{n}}, "y": {{none}}}' }],
      [{ query: '{a}', variables: '{{json}}' }],
      [{ query: '{a}', variables: '{{empty}}' }],
    ),
  },
  { name: 'query trống', collection: send([{ query: '', variables: '{"x":1}' }]) },
  {
    name: 'operationName',
    environment: { name: 'Tên "x"' },
    collection: send([{ query: '{a}', operationName: 'Q', variables: '{"x":1}' }], [{ query: '{a}', operationName: '{{name}}' }]),
  },
  {
    name: 'Content-Type gõ tay, khóa lạ',
    collection: send([{ query: '{a}' }, { key: 'Content-Type', value: 'application/graphql' }], [{ query: '{a}' }, { key: 'Content-Type', value: '' }], [{ query: '{a}', extensions: { a: 1 } }]),
  },
];
