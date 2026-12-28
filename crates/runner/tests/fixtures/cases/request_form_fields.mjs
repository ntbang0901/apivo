// form-data and urlencoded fields left empty or written unusually.
const files = { 'a.txt': 'nội dung', 'b.json': '{}' };
const text = { key: 'a', value: '1', type: 'text' };
const form = (formdata, ...header) => ({ files, collection: { item: [{ name: 'A', request: { method: 'POST', url: '__BASE__/a', header, body: { mode: 'formdata', formdata } } }] } });
const file = (more) => ({ key: 'f', type: 'file', ...more });
const notChosen = {
  ours: (expected) => { expected.console = []; },
  why: 's1post raises a warning instead of a console line, since warnings are in every report type',
  warnings: ['no file is selected for "f", so an empty file was sent'],
};

export default [
  { name: 'a file field with an empty src string sends an empty file', ...notChosen, ...form([text, file({ src: '' })]) },
  { name: 'a file field whose src is an empty variable sends an empty file', ...notChosen, environment: { path: '' }, ...form([text, file({ src: '{{path}}' })]) },
  { name: 'no file chosen raises a warning', ...notChosen, ...form([text, file({ src: [] })]) },
  { name: 'no file chosen but name and type set', ...notChosen, ...form([file({ src: '', fileName: 'x/y.csv', contentType: 'text/plain' })]) },
  { name: 'an empty contentType counts as unset', ...form([{ ...text, contentType: '' }, file({ src: 'a.txt', contentType: '' })]) },
  { name: 'a file field with base64 content in value', ...form([file({ value: 'eGlu', fileName: 'x.txt' }), file({ value: 'eGlu' }), file({ value: 'eGlu', src: null, fileName: 'q.json' })]) },
  { name: 'with both file and value the file wins', ...form([file({ value: 'eGlu', src: 'a.txt' })]) },
  { name: 'a fileName with a path sends only the name', ...form(['x/y/z.pdf', 'x/y/', 'C:\\x\\y.pdf', ''].map((fileName) => file({ src: 'a.txt', fileName }))) },
  { name: 'several files sharing one fileName', ...form([file({ src: ['a.txt', 'b.json'], fileName: 'n.txt' })]) },
  { name: 'a text field with fileName', ...form([{ ...text, fileName: 'x.txt' }]) },
  { name: 'an empty urlencoded string gives an empty body', collection: { item: [{ name: 'A', request: { method: 'POST', url: '__BASE__/a', body: { mode: 'urlencoded', urlencoded: '' } } }] } },
  { name: 'typed Content-Type with an empty boundary', ...form([text], { key: 'Content-Type', value: 'multipart/form-data; boundary=' }) },
  {
    name: 'base64 file body content missing = or containing newlines',
    collection: { item: ['Q09OVEVOVA', 'Q09O\nVEVO\r\n VA==', '-_-_'].map((content) => ({ name: 'A', request: { method: 'POST', url: '__BASE__/a', body: { mode: 'file', file: { content } } } })) },
  },
];
