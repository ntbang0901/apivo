// Script viết theo mọi hình dạng mà file collection cho phép, và script sai ở từng cấp.
import { script } from '../helpers.mjs';

const log = (text) => `console.log('${text}');`;
const before = (...lines) => script('prerequest', ...lines);
const after = (...lines) => script('test', ...lines);
const get = (name, ...event) => ({ name, event, request: `__BASE__/${name}` });

export default [
  {
    name: 'exec là chuỗi, mảng, rỗng hay thiếu; script là chuỗi hay mảng',
    collection: {
      item: [
        get(
          'a',
          { listen: 'prerequest', script: { exec: log('chuỗi') } },
          { listen: 'prerequest', script: { exec: `${log('dòng 1')}\n${log('dòng 2')}` } },
          { listen: 'prerequest', script: { exec: [`${log('phần tử')}\n${log('có nhiều dòng')}`, log('phần tử sau')] } },
          { listen: 'prerequest', script: { exec: ['const cắt = `dòng 1', 'dòng 2`;', 'console.log(cắt);'] } },
          { listen: 'prerequest', script: { exec: [] } },
          { listen: 'prerequest', script: { exec: '' } },
          { listen: 'prerequest', script: { type: 'text/javascript' } },
          { listen: 'prerequest' },
          { listen: 'prerequest', script: log('script là chuỗi') },
          { listen: 'prerequest', script: [log('script là mảng')] },
          after('// chỉ có chú thích'),
          after(log('hết')),
        ),
      ],
    },
  },
  {
    name: 'event tắt, loại lạ, type lạ, và các khóa mà Postman ghi thêm khi xuất file',
    collection: {
      item: [
        get(
          'a',
          { ...before(log('đã tắt')), disabled: true },
          { ...before(log('disabled false')), disabled: false },
          { listen: 'other', script: { exec: [log('loại lạ')] } },
          { listen: 'test', script: { type: 'text/plain', exec: [log('type lạ')] } },
          { id: 'e1', listen: 'test', script: { id: 's1', type: 'text/javascript', packages: {}, requests: {}, exec: [log('đủ khóa')] } },
        ),
      ],
    },
  },
  {
    name: 'mỗi cấp một lỗi khác nhau, test đứng trước chỗ lỗi vẫn được tính',
    collection: {
      event: [before(log('C'), "throw new RangeError('C hỏng');"), after("pm.test('C', () => {});", "throw { name: 'Riêng', message: 'object' };")],
      item: [
        {
          name: 'F',
          event: [before(log('F'), 'khong_co();'), after("pm.test('F', () => {});", "pm.expect(pm.response.code).to.equal(404);")],
          item: [
            get(
              'a',
              before("pm.variables.set('x', 'trước lỗi');", 'JSON.parse("{");'),
              after("pm.test('A', () => pm.expect(pm.variables.get('x')).to.equal('trước lỗi'));", 'pm.response.json().khong_co.sau;'),
            ),
          ],
        },
        get('b', after("pm.test('B', () => {});")),
      ],
    },
  },
  {
    name: 'script sai cú pháp ở một cấp không chạy dòng nào, các cấp khác vẫn chạy',
    why: 'Câu lỗi cú pháp là của QuickJS, không phải V8',
    ours: ({ scriptErrors }) => {
      scriptErrors[0].message = 'variable name expected';
    },
    collection: {
      event: [before(log('C')), after(log('C sau'), "pm.test('thiếu ngoặc', () => {")],
      item: [get('a', before('const = 1;'), after(log('A sau')))],
    },
  },
];
