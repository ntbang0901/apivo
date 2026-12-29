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
    body: {
      ...blankBody(),
      type: 'json',
      text: '{"a":"abc","b":"abcabc xabc abc1","c":"abc-abc"}',
    },
    scripts: { beforeRequest: "'abc'", afterResponse: '' },
  }),
};

it('counts and replaces everywhere sent, leaving names, descriptions, scripts and variables', () => {
  expect(countSame(doc, 'abc')).toBe(5);
  const next = replaceSame(doc, 'abc', '{{khóa}}');
  expect(next).toMatchObject({
    name: 'abc',
    description: 'abc',
    url: 'https://a.test/{{khóa}}?old={{abc}}',
    headers: [{ name: 'abc', value: 'Bearer {{khóa}}' }, { value: 'khác' }],
    body: { type: 'json', text: '{"a":"{{khóa}}","b":"abcabc xabc abc1","c":"{{khóa}}-{{khóa}}"}' },
    scripts: { beforeRequest: "'abc'" },
  });
  expect(countSame(next, 'abc')).toBe(0);
});

it('does not touch text merely containing the value', () => {
  const url = 'http://127.0.0.1:8181/giang/an?a=1&b=/x/&c=11';
  const request: Doc = { kind: 'request', ...blankRequest({ url }) };
  expect(replaceSame(request, 'an', '{{n}}')).toMatchObject({
    url: 'http://127.0.0.1:8181/giang/{{n}}?a=1&b=/x/&c=11',
  });
  expect(replaceSame(request, '1', '{{n}}')).toMatchObject({
    url: 'http://127.0.0.{{n}}:8181/giang/an?a={{n}}&b=/x/&c=11',
  });
  expect(countSame(request, '/x/')).toBe(1);
});
