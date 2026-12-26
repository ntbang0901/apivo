import { expect, it } from 'vitest';
import { readExpression } from '@/editor/expression';
import { responseRef } from './responseRef';

const id = '1a2b3c4d-0000-4000-8000-000000000000';

it('viết ra rồi đọc lại đúng request và đường dẫn', () => {
  for (const [name, path] of [
    ['Đăng nhập', '$.token'],
    ["Today's", "$['tên lạ'][0]"],
    ['a, b) | c "x"', '$["\\"]'],
    ['🎉', ''],
  ] as const) {
    const text = responseRef({ id, name }, path, 'auto') ?? '';
    const read = readExpression(text.slice(2, -2), []);
    expect(read?.source, text).toEqual({ kind: 'response', request: `${name} #1a2b3c4d`, path });
  }
  expect(responseRef({ id, name: 'A' }, '$.x')).toBe("{{$response('A #1a2b3c4d', '$.x')}}");
  expect(responseRef({ id, name: 'A' }, '')).toBe("{{$response('A #1a2b3c4d')}}");
});

it('đường dẫn có ngoặc nhọn thì không viết được', () => {
  expect(responseRef({ id, name: 'A{b}' }, '$.x')).toBe("{{$response('Ab #1a2b3c4d', '$.x')}}");
  expect(responseRef({ id, name: 'A' }, "$['{x}']")).toBeNull();
});
