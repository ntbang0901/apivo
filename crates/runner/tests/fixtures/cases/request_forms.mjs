// urlencoded bodies and form-data text fields.
const url = '__BASE__/a';
const f = (key, value, more) => ({ key, value, type: 'text', ...more });
const type = (value, more) => ({ key: 'Content-Type', value, ...more });
const send = (mode, list) => ({ item: list.map(([fields, ...header], at) => ({ name: `${at + 1}`, request: { method: 'POST', url, header, body: { mode, [mode]: fields } } })) });
const urlencoded = (...list) => send('urlencoded', list);
const formdata = (...list) => send('formdata', list);

const rows = [
  [[f('a', '1'), f('tat', '2', { disabled: true }), f('b', '3', { description: 'mô tả', uuid: '1' })]],
  [[f('tat', '1', { disabled: true })]],
  [[]],
  [null],
  [[f('', '1'), f('b', ''), f('c', null), { key: 'd', type: 'text' }]],
  [[f('a', 5), f('b', true), f('c', 1.5)]],
];
const names = [[[f('tên', 'Đỗ Ước 😀'), f('a[]', '1'), f('b[x][y]', 'd;e=f')]]];
const vars = { environment: { k: 'x&y', v: 'a=b&c d', empty: '' } };
const variables = [[[f('{{k}}', '{{v}}'), f('{{empty}}', '{{empty}}'), f('c', '{{none}}')]]];

export default [
  { name: 'urlencoded: disabled, empty, null, number rows', collection: urlencoded(...rows) },
  { name: 'urlencoded: Vietnamese, square brackets', collection: urlencoded(...names) },
  { name: 'urlencoded: variables in keys and values', ...vars, collection: urlencoded(...variables) },
  {
    name: 'urlencoded: special characters, already encoded parts and newlines are all encoded',
    collection: urlencoded([[f('k &=+%?/#é', "v &=+%?/#é~!*'()-._[]{}|\\^`\"<>@:;,$")]], [[f('a%20b', 'c%26d%zz')]], [[f('a', '1\n2\r\n3\t4')]]),
  },
  {
    name: 'urlencoded: adjacent repeated keys are all sent',
    collection: urlencoded([[f('a', '1'), f('a', '2'), f('a', '3', { disabled: true }), f('b', '4')]]),
  },
  {
    name: 'urlencoded written as text',
    collection: urlencoded(['a=1&b=2&c'], ['a%20b=1%262&c+d=e f']),
  },
  {
    name: 'urlencoded: a mismatched typed Content-Type is replaced',
    collection: urlencoded(
      [[f('a', '1')], type('application/x-www-form-urlencoded; charset=UTF-8')],
      [[f('a', '1')], { key: 'X-A', value: '1' }, type('application/json'), { key: 'X-B', value: '2' }],
      [[f('a', '1')], type('')],
      [[f('a', '1')], type('application/json', { disabled: true })],
      [[], type('application/x-www-form-urlencoded')],
    ),
  },
  { name: 'form-data: disabled, empty, null, number rows', collection: formdata(...rows) },
  { name: 'form-data: Vietnamese, square brackets', collection: formdata(...names) },
  { name: 'form-data: variables in keys and values', ...vars, collection: formdata(...variables) },
  {
    name: 'form-data: values keep newlines and quotes, repeated keys keep order',
    collection: formdata([[f('a', '1\n2\r\n3'), f('b', '"x" & y=%20+'), f('a', '2')]]),
  },
  {
    name: 'form-data: per-field Content-Type',
    environment: { c: 'text/x' },
    collection: formdata([[f('a', '{"x":1}', { contentType: 'application/json' }), f('b', '1', { contentType: '{{c}}; charset=utf-8' }), f('c', '1', { contentType: null })]]),
  },
  {
    name: 'form-data: an unknown type is sent as a text field',
    collection: formdata([[f('a', '1', { type: 'default' }), f('b', '2', { type: 'xyz' }), { key: 'c', value: '3' }]]),
  },
  {
    name: 'form-data: typed Content-Type',
    collection: formdata(
      [[f('a', '1')], type('multipart/form-data')],
      [[f('a', '1')], type('multipart/form-data; boundary=abc')],
      [[f('a', '1')], type('application/json')],
      [[f('a', '1')], type('')],
    ),
  },
];
