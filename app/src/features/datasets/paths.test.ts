import { expect, test } from 'vitest';
import { inWorkspace } from './paths';

test('file trong workspace ghi thành đường dẫn tương đối dùng được trên mọi máy', () => {
  expect(inWorkspace('/nhom/api', '/nhom/api/du-lieu/a.csv')).toBe('du-lieu/a.csv');
  expect(inWorkspace('C:\\nhom\\api', 'C:\\nhom\\api\\du-lieu\\a.csv')).toBe('du-lieu/a.csv');
  expect(inWorkspace('/nhom/api', '/nhom/api-cu/a.csv')).toBeNull();
});
