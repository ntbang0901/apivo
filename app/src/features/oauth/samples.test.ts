import { expect, it } from 'vitest';
import type { JsonValue, SampleView } from '@/engine/api';
import { likeliest, spotsOf } from './samples';

const sample = (body: JsonValue, more: Partial<SampleView> = {}): SampleView => ({
  status: 200,
  error: null,
  body,
  headers: [],
  cookies: [],
  ...more,
});
const paths = (body: JsonValue) => spotsOf(sample(body)).map(({ path }) => path);

it('chỉ ra từng giá trị bằng JSONPath, tên lạ nằm trong ngoặc', () => {
  const body = {
    data: { token: '****', 'hết hạn': 60, "a.b'c": true },
    list: [{ id: 1 }, 'hai'],
    trống: null,
    rỗng: {},
  };
  expect(paths(body)).toEqual([
    '$.data.token',
    "$.data['hết hạn']",
    "$.data['a.b\\'c']",
    '$.list[0].id',
    '$.list[1]',
  ]);
});

it('body chỉ là một chữ thì cả body là giá trị', () => {
  expect(paths('****')).toEqual(['$']);
  expect(paths(null)).toEqual([]);
});

it('body quá nhiều giá trị thì dừng lại chứ không treo', () => {
  expect(paths(Array.from({ length: 9_000 }, (_, at) => at))).toHaveLength(2_000);
});

it('đoán đúng chỗ có token, không nhầm sang refresh token hay loại token', () => {
  const body = {
    token_type: 'Bearer',
    refresh_token: '****',
    expires_in: 60,
    access_token: '****',
  };
  expect(likeliest(spotsOf(sample(body)))?.path).toBe('$.access_token');
  const cookies = [{ name: 'session', value: '' }];
  expect(likeliest(spotsOf(sample({ ok: true }, { cookies })))).toMatchObject({
    source: 'cookie',
    path: 'session',
  });
  expect(likeliest(spotsOf(sample({ ok: true })))).toBeUndefined();
});
