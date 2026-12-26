import { expect, it } from 'vitest';
import { layoutChanges } from './layout';

const apply = (old: string, next: string) => {
  const changes = layoutChanges(old, next);
  if (!changes) return null;
  let text = '';
  let at = 0;
  for (const { from, to, insert } of changes) {
    text += old.slice(at, from) + insert;
    at = to;
  }
  return text + old.slice(at);
};

it.each([
  ['{"a":1}', '{\n  "a": 1\n}'],
  ['  [ 1,2 ]\n\n', '[1, 2]'],
  ['a', 'a'],
  ['', ''],
  ['{"tên":"🙂 x"}', '{ "tên": "🙂 x" }'],
])('đổi %j thành %j mà chỉ đụng tới khoảng trắng', (old, next) => {
  expect(apply(old, next)).toBe(next);
});

it('khác nhau ở chỗ khác ngoài khoảng trắng thì không dám đổi', () => {
  expect(layoutChanges('a b', 'a c')).toBeNull();
  expect(layoutChanges('ab', 'a')).toBeNull();
  expect(layoutChanges('a', 'a;')).toBeNull();
});
