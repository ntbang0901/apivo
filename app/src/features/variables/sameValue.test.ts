import { expect, it } from 'vitest';
import type { Doc } from '@/engine/api';
import { blankBody, blankField, blankRequest } from '@/state/blank';
import { countSame, replaceSame } from './sameValue';

const doc: Doc = {
  kind: 'request',
  ...blankRequest({
    name: 'abc',
    description: 'abc',
    url: 'https://a.test/abc?old={{abc}}',
    headers: [
      blankField({ name: 'abc', value: 'Bearer abc' }),
      blankField({ name: 'X', value: 'khác' }),
    ],
    body: { ...blankBody(), type: 'json', text: '{"a":"abc","b":"abcabc"}' },
    scripts: { beforeRequest: "'abc'", afterResponse: '' },
  }),
};

it('đếm và thay mọi chỗ được gửi đi, chừa tên, mô tả, script và biến', () => {
  expect(countSame(doc, 'abc')).toBe(5);
  const next = replaceSame(doc, 'abc', '{{khóa}}');
  expect(next).toMatchObject({
    name: 'abc',
    description: 'abc',
    url: 'https://a.test/{{khóa}}?old={{abc}}',
    headers: [{ name: 'abc', value: 'Bearer {{khóa}}' }, { value: 'khác' }],
    body: { type: 'json', text: '{"a":"{{khóa}}","b":"{{khóa}}{{khóa}}"}' },
    scripts: { beforeRequest: "'abc'" },
  });
  expect(countSame(next, 'abc')).toBe(0);
});
