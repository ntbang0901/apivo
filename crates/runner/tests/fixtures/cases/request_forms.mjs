// Body urlencoded và các ô chữ của form-data.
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
  { name: 'urlencoded: dòng tắt, trống, null, số', collection: urlencoded(...rows) },
  { name: 'urlencoded: tiếng Việt, ngoặc vuông', collection: urlencoded(...names) },
  { name: 'urlencoded: biến trong khóa và giá trị', ...vars, collection: urlencoded(...variables) },
  {
    name: 'urlencoded: ký tự đặc biệt, phần đã mã hóa, xuống dòng đều được mã hóa',
    collection: urlencoded([[f('k &=+%?/#é', "v &=+%?/#é~!*'()-._[]{}|\\^`\"<>@:;,$")]], [[f('a%20b', 'c%26d%zz')]], [[f('a', '1\n2\r\n3\t4')]]),
  },
  {
    name: 'urlencoded: trùng khóa nằm liền nhau gửi đủ',
    collection: urlencoded([[f('a', '1'), f('a', '2'), f('a', '3', { disabled: true }), f('b', '4')]]),
  },
  {
    name: 'urlencoded viết dạng chữ',
    collection: urlencoded(['a=1&b=2&c'], ['a%20b=1%262&c+d=e f']),
  },
  {
    name: 'urlencoded: Content-Type gõ tay không khớp thì bị thay',
    collection: urlencoded(
      [[f('a', '1')], type('application/x-www-form-urlencoded; charset=UTF-8')],
      [[f('a', '1')], { key: 'X-A', value: '1' }, type('application/json'), { key: 'X-B', value: '2' }],
      [[f('a', '1')], type('')],
      [[f('a', '1')], type('application/json', { disabled: true })],
      [[], type('application/x-www-form-urlencoded')],
    ),
  },
  { name: 'form-data: dòng tắt, trống, null, số', collection: formdata(...rows) },
  { name: 'form-data: tiếng Việt, ngoặc vuông', collection: formdata(...names) },
  { name: 'form-data: biến trong khóa và giá trị', ...vars, collection: formdata(...variables) },
  {
    name: 'form-data: giá trị giữ nguyên xuống dòng, nháy, trùng khóa giữ thứ tự',
    collection: formdata([[f('a', '1\n2\r\n3'), f('b', '"x" & y=%20+'), f('a', '2')]]),
  },
  {
    name: 'form-data: Content-Type riêng của từng ô',
    environment: { c: 'text/x' },
    collection: formdata([[f('a', '{"x":1}', { contentType: 'application/json' }), f('b', '1', { contentType: '{{c}}; charset=utf-8' }), f('c', '1', { contentType: null })]]),
  },
  {
    name: 'form-data: type lạ thì gửi như ô chữ',
    collection: formdata([[f('a', '1', { type: 'default' }), f('b', '2', { type: 'xyz' }), { key: 'c', value: '3' }]]),
  },
  {
    name: 'form-data: Content-Type gõ tay',
    collection: formdata(
      [[f('a', '1')], type('multipart/form-data')],
      [[f('a', '1')], type('multipart/form-data; boundary=abc')],
      [[f('a', '1')], type('application/json')],
      [[f('a', '1')], type('')],
    ),
  },
];
