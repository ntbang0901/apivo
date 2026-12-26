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
  it('sau {{ hiện mọi biến dùng được, mỗi tên một lần', () => {
    expect(labels('{{')).toEqual(['baseUrl', 'userId', 'token', '$guid']);
  });

  it('lọc theo chữ đang gõ, tên bắt đầu bằng chữ đó đứng trước', () => {
    expect(labels('x{{u')).toEqual(['userId', 'baseUrl', '$guid']);
  });

  it('chọn xong thì thay cả chỗ đang gõ, kể cả }} đã có sẵn', () => {
    const [first] = suggestionsAt('a/{{ba}}/b', 6, sources);
    expect(first).toMatchObject({ from: 2, to: 8, text: '{{baseUrl}}' });
  });

  it('không lộ giá trị của biến bí mật', () => {
    const token = suggestionsAt('{{tok', 5, sources)[0];
    expect(token?.detail).toBe('••••••');
  });

  it('gợi ý cho cả ô, ví dụ tên header', () => {
    const list = { ...sources, suggestions: ['Accept', 'Content-Type', 'X-Content'] };
    const found = (value: string) => suggestionsAt(value, value.length, list);
    expect(found('cont').map(({ label }) => label)).toEqual(['Content-Type', 'X-Content']);
    expect(found('Accept')).toEqual([]);
    expect(found('')).toEqual([]);
  });
});
