import { CompletionContext } from '@codemirror/autocomplete';
import { EditorState } from '@codemirror/state';
import { expect, test } from 'vitest';
import { freeSourceName, freeViewName } from './actions';
import { countPlaceholders, offsetOf, sqlCompletions, sqlName } from './sql';

const suggest = (sql: string) => {
  const at = sql.indexOf('|');
  const state = EditorState.create({ doc: sql.replace('|', '') });
  const source = sqlCompletions([
    { name: 'khach', columns: ['ma', 'ten'] },
    { name: 'đơn hàng', columns: ['ma_don'] },
  ]);
  const result = source(new CompletionContext(state, at, true));
  return result && 'options' in result ? result.options.map(({ label }) => label) : [];
};

test('suggests columns of the table the query reads', () => {
  const found = suggest('SELECT | FROM khach');
  expect(found).toContain('ten');
  expect(found).not.toContain('ma_don');
  expect(found).toContain('đơn hàng');
});

test("after a dot only that table's columns are suggested", () => {
  expect(suggest('SELECT "đơn hàng".| FROM khach')).toEqual(['ma_don']);
});

test('names that are SQL keywords are quoted, other words are not', () => {
  expect(sqlName('order')).toBe('"order"');
  expect(sqlName('Group')).toBe('"Group"');
  expect(sqlName('key')).toBe('key');
  expect(sqlName('orders')).toBe('orders');
});

test('a numbered parameter used several times needs only one field', () => {
  expect(countPlaceholders('SELECT ?1, ?1')).toBe(1);
  expect(countPlaceholders('SELECT ?2 FROM a WHERE b = ?1')).toBe(2);
  expect(countPlaceholders('SELECT $1, $1')).toBe(1);
  expect(countPlaceholders('SELECT ?, ?')).toBe(2);
});

test('a name with spaces must be quoted', () => {
  expect(sqlName('đơn hàng')).toBe('"đơn hàng"');
  expect(sqlName('khách_2')).toBe('khách_2');
});

test('counts placeholders, skipping question marks in strings and comments', () => {
  expect(countPlaceholders("SELECT ?, '?' -- ?\n/* ? */ WHERE a = ?")).toBe(2);
  expect(countPlaceholders('SELECT $2, $1, $2')).toBe(2);
});

test('converts a character position into a string position', () => {
  expect(offsetOf('😀 SELECT', 2)).toBe(3);
});

test('a table name taken from the file name is usable in SQL and unique', () => {
  expect(freeSourceName('Khách hàng (2).csv', [])).toBe('Khách_hàng_2');
  expect(freeSourceName('2026-03.csv', [])).toBe('data_2026_03');
  expect(freeSourceName('khach.csv', ['Khach'])).toBe('khach_2');
  expect(freeViewName('New view', ['new view'])).toBe('New view 2');
});
