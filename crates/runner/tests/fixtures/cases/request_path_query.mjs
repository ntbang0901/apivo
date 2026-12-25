// Biến path :tên và bảng query của URL dạng object.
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
    name: 'biến path: giá trị gõ tay, ký tự đặc biệt, có {{biến}} bên trong',
    environment: { base, v: 'a b/c' },
    collection: urls(pathValues),
  },
  {
    name: 'biến path trống, null, thiếu value hay thiếu khai báo thì giữ nguyên :tên',
    environment: { base, empty: '' },
    collection: urls(pathEmpty),
  },
  {
    name: 'biến path dạng :tên.đuôi được thay phần tên, các dạng ghép khác thì không',
    environment: { base },
    collection: urls([
      { path: [':id.json', ':id-x', 'x:id', ':ID', ':'], variable: [{ key: 'id', value: '7' }, { key: '', value: '8' }] },
      { path: [':id.json', ':a:b'], variable: [{ key: 'id.json', value: '7.json' }, { key: 'a', value: '1' }, { key: 'a:b', value: '3' }] },
      { path: [':tên có dấu', ':a_b-c'], variable: [{ key: 'tên có dấu', value: '1' }, { key: 'a_b-c', value: '2' }] },
    ]),
  },
  {
    name: 'biến path trùng tên, khai hai lần, bị tắt, trỏ sang nhau, trùng tên với biến environment',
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
    name: 'URL dạng chữ có :tên thì giữ nguyên',
    environment: { base, id: 'env' },
    collection: { item: [{ name: 'A', request: '{{base}}/u/:id/x?y=:id' }] },
  },
  {
    name: 'dòng query tắt, trống, null, thiếu value',
    environment: { base },
    collection: urls(queryRows),
  },
  {
    name: 'ký tự đặc biệt và phần đã mã hóa trong khóa, giá trị query gõ tay',
    environment: { base },
    collection: urls(typed),
  },
  {
    name: 'ký tự đặc biệt trong query tới từ biến, biến rỗng',
    environment: { base, v: 'a&b=c+e%f g?h', hash: 'a#b', empty: '' },
    collection: urls([query(['x', '{{v}}'], ['{{v}}', '1'], ['z', '2']), query(['x', '{{hash}}'], ['y', '1']), query(['x', '{{empty}}'], ['{{empty}}', '1'], ['{{none}}', '{{none}}'])]),
  },
  {
    name: 'lặp khóa query giữ đúng thứ tự, có mô tả và hash',
    environment: { base },
    collection: urls([{ ...query(['x', '1'], ['y', '3', { description: 'mô tả', type: 'text' }], ['x', '2'], ['x[]', '4']), hash: 'mục 1' }]),
  },
  {
    name: 'query là chữ, object, mảng chữ, trống, null',
    environment: { base },
    collection: urls([{ query: 'x=1&y=a b&z' }, { query: { x: '1', y: 'a b' } }, { query: ['x=1', 'y'] }, { query: [] }, { query: null }]),
  },
  {
    name: 'raw cũ không khớp thì theo host, path, query',
    environment: { base },
    collection: urls([{ raw: 'http://khac.test/cu?x=1#h', path: ['moi'], ...query(['y', '2']) }, { raw: '', path: ['moi'] }]),
  },
  {
    name: 'script đụng vào request không làm URL đổi khác',
    environment: { base, v: 'a b/c', empty: '' },
    collection: urls([...pathValues, ...pathEmpty, ...queryRows, ...typed], { event: [script('prerequest', "pm.request.headers.add({ key: 'X-S', value: '1' });")] }),
  },
];
