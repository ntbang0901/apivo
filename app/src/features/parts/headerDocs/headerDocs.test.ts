import { expect, test } from 'vitest';
import { explainHeader } from '.';

test('recognizes a header by name, ignoring case', () => {
  expect(explainHeader('ETag')).toBe(explainHeader('etag'));
  expect(explainHeader('X-RateLimit-Remaining')).toContain('Requests left in this window');
  expect(explainHeader('constructor')).toBeUndefined();
  expect(explainHeader('X-Rieng-Cua-Toi')).toBeUndefined();
});
