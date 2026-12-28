// :name path variables and the query table of a URL object.
import { script } from '../helpers.mjs';

const urls = (list, more) => ({
  item: list.map(({ path = ['a'], ...rest }, at) => ({ name: `${at + 1}`, ...more, request: { method: 'GET', url: { host: ['{{base}}'], path, ...rest } } })),
});
const base = '__BASE__';
const id = (value, ...path) => ({ path: ['u', ':id', ...path], variable: [{ key: 'id', value }] });
const query = (...pairs) => ({ query: pairs.map(([key, value, more]) => ({ key, value, ...more })) });

const pathValues = [id('7', 'x'), id('a/b?c#d e&f=g+h%i%20:j@k'), id('Đỗ 😀'), id('{{v}}'), id('{{none}}'), id('..'), id(' ')];
const pathEmpty = [id('', 'x'), id(null, 'x'), { path: [':id', 'x'], variable: [{ key: 'id' }] }, { path: [':id', 'x'] }, id('{{empty}}', 'x')];
const queryRows = [
  query(['x', '1', { disabled: true }], ['y', '2']),
  query(['x', '1', { disabled: true }]),
  query(['', '1'], ['y', '']),
  query(['', ''], ['x', '1'], ['', ''], ['y', '2'], ['', '']),
  query(['x', null], ['y'], [null, '1'], [null, null], ['z', '1']),
];
const typed = [
  query(['q&a=b#c+d%e f?g', 'q&a=b#c+d%e f?g/h:i@j;k,l']),
  query(['đã mã hóa', 'a%20b%26c%2Bd%zz']),
  query(["x'y", '\'"<>[]{}|\\^`']),
  query(['x', 'a\nb\tc\r\n']),
];

export default [
  {
    name: 'path variables: typed values, special characters, containing {{variables}}',
    environment: { base, v: 'a b/c' },
    collection: urls(pathValues),
  },
  {
    name: 'an empty, null, valueless or undeclared path variable stays :name',
    environment: { base, empty: '' },
    collection: urls(pathEmpty),
  },
  {
    name: 'path variables like :name.ext replace the name, other joined forms do not',
    environment: { base },
    collection: urls([
      { path: [':id.json', ':id-x', 'x:id', ':ID', ':'], variable: [{ key: 'id', value: '7' }, { key: '', value: '8' }] },
      { path: [':id.json', ':a:b'], variable: [{ key: 'id.json', value: '7.json' }, { key: 'a', value: '1' }, { key: 'a:b', value: '3' }] },
      { path: [':tên có dấu', ':a_b-c'], variable: [{ key: 'tên có dấu', value: '1' }, { key: 'a_b-c', value: '2' }] },
    ]),
  },
  {
    name: 'path variables repeated, declared twice, disabled, pointing at each other, clashing with environment variables',
    environment: { base, id: 'env', seg: ':id', n: 'id' },
    collection: urls([
      { path: [':id', ':id'], variable: [{ key: 'id', value: '7' }] },
      { path: [':id'], variable: [{ key: 'id', value: '7' }, { key: 'id', value: '8' }] },
      { path: [':id'], variable: [{ key: 'id', value: '7', disabled: true }] },
      { path: [':a'], variable: [{ key: 'a', value: ':b' }, { key: 'b', value: '7' }] },
      { path: [':id', '{{id}}', ':x'], variable: [{ key: 'id', value: 'path' }] },
      { path: ['{{seg}}', ':{{n}}'], variable: [{ key: 'id', value: '7' }] },
      { path: ['a'], query: [{ key: 'x', value: ':id' }], variable: [{ key: 'id', value: '7' }] },
    ]),
  },
  {
    name: 'a text URL with :name stays as is',
    environment: { base, id: 'env' },
    collection: { item: [{ name: 'A', request: '{{base}}/u/:id/x?y=:id' }] },
  },
  {
    name: 'query rows disabled, empty, null, without value',
    environment: { base },
    collection: urls(queryRows),
  },
  {
    name: 'special characters and encoded parts in typed query keys and values',
    environment: { base },
    collection: urls(typed),
  },
  {
    name: 'special characters in the query coming from variables, empty variable',
    environment: { base, v: 'a&b=c+e%f g?h', hash: 'a#b', empty: '' },
    collection: urls([query(['x', '{{v}}'], ['{{v}}', '1'], ['z', '2']), query(['x', '{{hash}}'], ['y', '1']), query(['x', '{{empty}}'], ['{{empty}}', '1'], ['{{none}}', '{{none}}'])]),
  },
  {
    name: 'repeated query keys keep order, with description and hash',
    environment: { base },
    collection: urls([{ ...query(['x', '1'], ['y', '3', { description: 'mô tả', type: 'text' }], ['x', '2'], ['x[]', '4']), hash: 'mục 1' }]),
  },
  {
    name: 'query as text, object, text array, empty, null',
    environment: { base },
    collection: urls([{ query: 'x=1&y=a b&z' }, { query: { x: '1', y: 'a b' } }, { query: ['x=1', 'y'] }, { query: [] }, { query: null }]),
  },
  {
    name: 'a stale raw that disagrees loses to host, path, query',
    environment: { base },
    collection: urls([{ raw: 'http://khac.test/cu?x=1#h', path: ['moi'], ...query(['y', '2']) }, { raw: '', path: ['moi'] }]),
  },
  {
    name: 'a script touching the request does not change the URL',
    environment: { base, v: 'a b/c', empty: '' },
    collection: urls([...pathValues, ...pathEmpty, ...queryRows, ...typed], { event: [script('prerequest', "pm.request.headers.add({ key: 'X-S', value: '1' });")] }),
  },
];
