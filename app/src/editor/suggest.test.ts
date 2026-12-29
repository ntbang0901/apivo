import { describe, expect, it } from 'vitest';
import type { VisibleVariable } from '@/engine/api';
import { suggestionsAt } from './suggest';

const variable = (name: string, scopeName: string, extra: Partial<VisibleVariable> = {}) =>
  ({
    name,
    value: `${name}-value`,
    secret: false,
    origin: 'environment',
    scope: scopeName,
    scopeName,
    shadowed: false,
    empty: false,
    fromVault: null,
    ...extra,
  }) satisfies VisibleVariable;

const sources = {
  variables: [
    variable('baseUrl', 'Dev'),
    variable('userId', 'Dev'),
    variable('baseUrl', 'Shop', { shadowed: true }),
    variable('token', 'Shop', { secret: true, value: null }),
  ],
  dynamic: [{ name: '$guid', about: 'UUID v4' }],
};
const labels = (value: string, caret = value.length) =>
  suggestionsAt(value, caret, sources).map(({ label }) => label);

describe('suggestionsAt', () => {
  it('after {{ every usable variable is listed, each name once', () => {
    expect(labels('{{')).toEqual(['baseUrl', 'userId', 'token', '$guid']);
  });

  it('filters by what is typed, names starting with it first', () => {
    expect(labels('x{{u')).toEqual(['userId', 'baseUrl', '$guid']);
  });

  it('choosing replaces everything being typed, including an existing }}', () => {
    const [first] = suggestionsAt('a/{{ba}}/b', 6, sources);
    expect(first).toMatchObject({ from: 2, to: 8, text: '{{baseUrl}}' });
  });

  it('does not reveal values of secret variables', () => {
    const token = suggestionsAt('{{tok', 5, sources)[0];
    expect(token?.detail).toBe('••••••');
  });

  it('after a pipe it suggests functions and selects the part to fill in', () => {
    const functions = [
      { name: 'base64', args: '', about: 'Mã hóa Base64' },
      { name: 'hmacSha256', args: 'khóa', about: 'Ký' },
      { name: 'date', args: "'YYYY-MM-DD', 'UTC'?", about: 'Thời điểm' },
    ];
    const found = (value: string, caret = value.length) =>
      suggestionsAt(value, caret, { ...sources, functions });
    const apply = (value: string, index = 0, caret = value.length) => {
      const one = found(value, caret)[index];
      return one && value.slice(0, one.from) + one.text + value.slice(one.to);
    };
    expect(apply('{{token | ba')).toBe('{{token | base64}}');
    expect(apply('x={{token|}}&y', 0, 10)).toBe('x={{token| base64}}&y');
    expect(apply('{{ba | base64}}/x', 0, 4)).toBe('{{baseUrl | base64}}/x');
    expect(apply('{{a | ba | date("H")}}', 0, 8)).toBe('{{a | base64 | date("H")}}');
    expect(found('{{?a | base64}}', 3)).toEqual([]);
    const [hmac] = found('{{a | hm');
    expect(hmac?.text.slice(...(hmac.select ?? [0, 0]))).toBe('khóa');
    expect(found('{{a | da')[0]?.text).toBe(" date('YYYY-MM-DD')}}");
    expect(found('{{?Kho|HN|')).toEqual([]);
    expect(found('{{?Kho | ')).toHaveLength(3);
    expect(found('{{')).toHaveLength(7);
    expect(found('{{$res')[0]?.picker).toBe('response');
  });

  it('suggests for the whole field, for example header names', () => {
    const list = { ...sources, suggestions: ['Accept', 'Content-Type', 'X-Content'] };
    const found = (value: string) => suggestionsAt(value, value.length, list);
    expect(found('cont').map(({ label }) => label)).toEqual(['Content-Type', 'X-Content']);
    expect(found('Accept')).toEqual([]);
    expect(found('')).toEqual([]);
  });
});
