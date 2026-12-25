import { expect, it } from 'vitest';
import { findFlaws } from './jsonFlaws';

const fixed = (text: string) => {
  let next = '';
  let at = 0;
  for (const { from, to, insert } of findFlaws(text)) {
    next += text.slice(at, from) + insert;
    at = to;
  }
  return next + text.slice(at);
};

it('ngoặc kép cong thành ngoặc thẳng, chữ bên trong còn nguyên nghĩa', () => {
  expect(fixed('{ “tên”: „Bưởi” }')).toBe('{ "tên": "Bưởi" }');
  expect(JSON.parse(fixed('[“nói "chào"”]'))).toEqual(['nói "chào"']);
  expect(fixed('{ “tên: 1 }')).toBe('{ "tên: 1 }');
});

it('bỏ dấu phẩy thừa, kể cả khi sau nó là ghi chú', () => {
  expect(JSON.parse(fixed('{ "a": [1, 2, ], }'))).toEqual({ a: [1, 2] });
  expect(fixed('{ "a": 1, // hết\n}')).toBe('{ "a": 1 // hết\n}');
});

it.each([
  '{ "a": "nói “chào”, }" }',
  '{ "a": {{giá,}} }',
  '{ "a": "\\", ]" }',
  '// “ghi chú”, ]\n1',
  '{ "a": 1, "b": 2 }',
  '',
])('không bắt lỗi ở %j', (text) => {
  expect(findFlaws(text)).toEqual([]);
});
