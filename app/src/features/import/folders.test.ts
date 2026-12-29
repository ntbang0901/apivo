import { expect, test } from 'vitest';
import { together } from './folders';

test('merges folders differing in only one segment', () => {
  expect(together(['~/c/Code/User/t', '~/c/Cursor/User/t'])).toEqual(['~/c/{Code, Cursor}/User/t']);
});

test('differing in more than one segment or in length, each is listed', () => {
  for (const paths of [['~/a'], ['~/a/b', '~/c/d'], ['~/a', '~/a/b'], []]) {
    expect(together(paths)).toEqual(paths);
  }
});
