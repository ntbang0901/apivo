import { expect, test } from 'vitest';
import { together } from './folders';

test('gộp những thư mục chỉ khác một chặng', () => {
  expect(together(['~/c/Code/User/t', '~/c/Cursor/User/t'])).toEqual(['~/c/{Code, Cursor}/User/t']);
});

test('khác hơn một chặng hay khác độ dài thì liệt kê từng cái', () => {
  for (const paths of [['~/a'], ['~/a/b', '~/c/d'], ['~/a', '~/a/b'], []]) {
    expect(together(paths)).toEqual(paths);
  }
});
