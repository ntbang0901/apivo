// Files in form-data and file bodies.
const url = '__BASE__/a';
const files = { 'a.txt': 'nội dung a', 'b.json': '{"b":1} // c', c: 'không đuôi', 'd.xyzw': '?', 'trong.txt': '', 'ảnh đẹp.PNG': 'PNG', "a'b (1).txt": 'P', 'a%20b.txt': '%', 'a;b=c.txt': ';', '.env': 'E' };
const text = (key, value) => ({ key, value, type: 'text' });
const file = (key, src, more) => ({ key, type: 'file', src, ...more });
const form = (...list) => ({ item: list.map((formdata, at) => ({ name: `${at + 1}`, request: { method: 'POST', url, body: { mode: 'formdata', formdata } } })) });
// With a typed Content-Type both sides order headers alike, so the case here is only about content.
const typed = [{ key: 'Content-Type', value: 'x/y' }];
const body = (...list) => ({ item: list.map(([value, more], at) => ({ name: `${at + 1}`, request: { method: 'POST', url, header: typed, body: { mode: 'file', file: value }, ...more } })) });

const common = 'json txt csv html css md log sql pdf doc docx xls xlsx ppt pptx zip gz 7z png jpg jpeg gif webp svg bmp mp3 mp4 mov bin pem p12'.split(' ').map((extension) => `f.${extension}`);

export default [
  {
    name: 'form-data: Content-Type for common extensions',
    files: Object.fromEntries(common.map((name) => [name, 'x'])),
    collection: form(common.map((name) => file('f', name))),
  },
  {
    name: 'form-data: one file, several, mixed with text fields, repeated keys',
    newman: 'Newman 6.2.3 only sends the first file of a field with several',
    files,
    collection: form([file('f', 'a.txt')], [file('f', ['a.txt'])], [text('a', '1'), file('f', ['a.txt', 'b.json']), text('b', '2'), file('f', 'c')]),
  },
  {
    name: 'form-data: empty file, unknown extension, hidden file, uppercase extension',
    files,
    collection: form([file('a', 'trong.txt'), file('b', 'd.xyzw'), file('c', '.env')]),
  },
  {
    name: 'form-data: file names with accents, single quote, brackets, percent, semicolon',
    files,
    collection: form([file('a', 'ảnh đẹp.PNG'), file('b', "a'b (1).txt"), file('c', 'a%20b.txt'), file('d', 'a;b=c.txt')]),
  },
  {
    name: 'form-data: path, fileName and contentType taken from variables',
    newman: 'Newman 6.2.3 only sends the first file of a field with several',
    files,
    environment: { p: 'a.txt', q: 'b.json', n: 'x.y', c: 'q/w' },
    collection: form([file('f', '{{p}}'), file('g', ['{{p}}', './{{q}}']), file('h', 'a.txt', { fileName: '{{n}}', contentType: '{{c}}' })]),
  },
  {
    name: 'form-data: custom fileName and contentType',
    files,
    collection: form(
      [file('a', 'a.txt', { contentType: 'application/x' }), file('b', 'a.txt', { contentType: null, fileName: null })],
      [file('a', 'a.txt', { fileName: 'khac.pdf' }), file('b', 'a.txt', { fileName: '' })],
      [file('a', ['a.txt', 'b.json'], { fileName: 'khac.pdf', contentType: 'x/y' })],
    ),
  },
  {
    name: 'form-data: a disabled file field does not touch the file',
    files,
    collection: form([text('a', '1'), file('f', 'khong.co', { disabled: true })]),
  },
  {
    name: 'form-data: a text field with a leftover src, a file field with a leftover value',
    files,
    collection: form([{ key: 'a', type: 'text', src: 'a.txt' }, { key: 'b', type: 'text', value: '1', src: 'a.txt' }, { key: 'c', type: 'file', src: 'a.txt', value: null }]),
  },
  {
    name: 'file body: typed path, text form, from a variable',
    files,
    environment: { p: 'a.txt' },
    collection: body([{ src: 'a.txt' }], ['a.txt'], [{ src: './{{p}}' }], [{ src: 'ảnh đẹp.PNG' }], [{ src: 'trong.txt' }], [{ src: 'a.txt' }, { method: 'PUT' }]),
  },
  {
    name: 'a JSON file body keeps its comments',
    files,
    collection: { item: [{ name: 'A', request: { method: 'POST', url, header: typed, body: { mode: 'file', file: { src: 'b.json' }, options: { raw: { language: 'json' } } } } }] },
  },
  {
    name: 'file body written inline in the collection',
    files,
    collection: body([{ content: 'eGluIGNow6Bv' }], [{ src: 'a.txt', content: 'eA==' }]),
  },
  {
    name: 'GET drops a file body unless told to keep it',
    files,
    collection: {
      item: [{}, { protocolProfileBehavior: { disableBodyPruning: true } }].map((more, at) => ({ name: `${at + 1}`, ...more, request: { method: 'GET', url, header: typed, body: { mode: 'file', file: { src: 'a.txt' } } } })),
    },
  },
];
