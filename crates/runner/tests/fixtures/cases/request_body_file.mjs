// Body là một file: thứ tự hai header tự thêm.
const url = '__BASE__/a';

export default [
  {
    name: 'body là file: Content-Type tự thêm nằm sau Content-Length',
    files: { 'a.txt': 'x' },
    collection: { item: [{ name: 'A', request: { method: 'POST', url, body: { mode: 'file', file: { src: 'a.txt' } } } }] },
  },
];
