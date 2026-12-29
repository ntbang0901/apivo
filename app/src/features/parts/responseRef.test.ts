import { expect, it } from 'vitest';
import { readExpression } from '@/editor/expression';
import { responseRef } from './responseRef';

const id = '1a2b3c4d-0000-4000-8000-000000000000';

it('writing then reading back gives the same request and path', () => {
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

it('a path with braces cannot be written', () => {
  expect(responseRef({ id, name: 'A{b}' }, '$.x')).toBe("{{$response('Ab #1a2b3c4d', '$.x')}}");
  expect(responseRef({ id, name: 'A' }, "$['{x}']")).toBeNull();
});
