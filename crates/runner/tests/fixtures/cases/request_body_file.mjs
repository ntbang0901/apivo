// A file body: the order of the two added headers.
const url = '__BASE__/a';

export default [
  {
    name: 'file body: the added Content-Type comes after Content-Length',
    files: { 'a.txt': 'x' },
    collection: { item: [{ name: 'A', request: { method: 'POST', url, body: { mode: 'file', file: { src: 'a.txt' } } } }] },
  },
];
