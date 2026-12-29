import { expect, it } from 'vitest';
import { readAssertion } from './assertion';

it.each([
  ['expected 5 to equal 3', null, '3', '5'],
  ['giá sai: expected 5 to equal 3', 'giá sai', '3', '5'],
  ['expected response to have status code 404 but got 200', null, 'status code 404', '200'],
  [
    "expected 'Content-Type' response header to be 'x' but got 'application/json'",
    "'Content-Type' response header",
    "'x'",
    "'application/json'",
  ],
  ['expected [ 1, 2 ] to have a length of 3 but got 2', '[ 1, 2 ]', 'a length of 3', '2'],
  ["expected { a: 1 } to have property 'a' of 2, but got 1", '{ a: 1 }', "property 'a' of 2", '1'],
  ['expected 200 to be one of [ 1, 2 ]', null, 'one of [ 1, 2 ]', '200'],
  ['expected 7 to be within 1..3', null, 'within 1..3', '7'],
  ['expected undefined to exist', null, 'to exist', 'undefined'],
  ['expected 5 to not equal 5', null, 'to not equal 5', '5'],
  ["expected '' to deeply equal { a: 'z' }", null, "{ a: 'z' }", "''"],
])('%s', (message, lead, expected, actual) => {
  expect(readAssertion(message)).toEqual({ lead, expected, actual });
});

it('words inside a value are not taken for a comparison sentence', () => {
  expect(readAssertion("expected { a: 'x to be y it\\'s' } to deeply equal { a: 'z' }")).toEqual({
    lead: null,
    expected: "{ a: 'z' }",
    actual: "{ a: 'x to be y it\\'s' }",
  });
  expect(readAssertion("expected '5 but got 6' to equal '7'")?.actual).toBe("'5 but got 6'");
});

it.each([
  'TypeError: Cannot read properties of null',
  'Error: expected lung tung',
  "expected 'chưa đóng to equal 3",
  'expected data to satisfy schema but found following errors: \ndata should be array',
  '',
])('does not guess when unsure: %s', (message) => {
  expect(readAssertion(message)).toBeNull();
});

it('the response size assertion splits into two numbers', () => {
  expect(readAssertion('expected response size to equal 5 but got 12')).toMatchObject({
    expected: '5',
    actual: '12',
  });
});
