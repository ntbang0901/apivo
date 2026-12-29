import { expect, test } from 'vitest';
import { inWorkspace } from './paths';

test('a file inside the workspace is written as a relative path that works on any machine', () => {
  expect(inWorkspace('/nhom/api', '/nhom/api/du-lieu/a.csv')).toBe('du-lieu/a.csv');
  expect(inWorkspace('C:\\nhom\\api', 'C:\\nhom\\api\\du-lieu\\a.csv')).toBe('du-lieu/a.csv');
  expect(inWorkspace('/nhom/api', '/nhom/api-cu/a.csv')).toBeNull();
});
