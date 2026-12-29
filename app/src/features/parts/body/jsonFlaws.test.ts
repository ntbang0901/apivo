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

it('curly double quotes become straight ones, the text inside keeping its meaning', () => {
  expect(fixed('{ “tên”: „Bưởi” }')).toBe('{ "tên": "Bưởi" }');
  expect(JSON.parse(fixed('[“nói "chào"”]'))).toEqual(['nói "chào"']);
  expect(fixed('{ “tên: 1 }')).toBe('{ "tên: 1 }');
});

it('curly single quotes become straight too, and apostrophes inside words stay', () => {
  expect(fixed('{ ‘tên’: ‘Bưởi’ }')).toBe('{ "tên": "Bưởi" }');
  expect(JSON.parse(fixed('[‘it’s, ok’\n]'))).toEqual(['it’s, ok']);
});

it('odd spaces and invisible characters outside strings are changed or removed', () => {
  expect(fixed('\ufeff{\u00a0\u00a0"a\u00a0b":\u200b1 }')).toBe('{ "a\u00a0b":1 }');
});

it('removes trailing commas, even when a comment follows', () => {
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
])('does not flag %j', (text) => {
  expect(findFlaws(text)).toEqual([]);
});
