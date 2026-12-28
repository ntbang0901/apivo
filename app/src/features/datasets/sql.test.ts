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

test('gợi ý cột của đúng bảng câu đang đọc', () => {
  const found = suggest('SELECT | FROM khach');
  expect(found).toContain('ten');
  expect(found).not.toContain('ma_don');
  expect(found).toContain('đơn hàng');
});

test('sau dấu chấm chỉ gợi ý cột của bảng đó', () => {
  expect(suggest('SELECT "đơn hàng".| FROM khach')).toEqual(['ma_don']);
});

test('tên trùng từ khóa SQL cũng phải bọc nháy, từ khác thì không', () => {
  expect(sqlName('order')).toBe('"order"');
  expect(sqlName('Group')).toBe('"Group"');
  expect(sqlName('key')).toBe('key');
  expect(sqlName('orders')).toBe('orders');
});

test('tham số đánh số dùng lại nhiều chỗ chỉ cần một ô', () => {
  expect(countPlaceholders('SELECT ?1, ?1')).toBe(1);
  expect(countPlaceholders('SELECT ?2 FROM a WHERE b = ?1')).toBe(2);
  expect(countPlaceholders('SELECT $1, $1')).toBe(1);
  expect(countPlaceholders('SELECT ?, ?')).toBe(2);
});

test('tên có dấu cách phải bọc nháy', () => {
  expect(sqlName('đơn hàng')).toBe('"đơn hàng"');
  expect(sqlName('khách_2')).toBe('khách_2');
});

test('đếm chỗ điền, bỏ qua dấu hỏi trong chữ và chú thích', () => {
  expect(countPlaceholders("SELECT ?, '?' -- ?\n/* ? */ WHERE a = ?")).toBe(2);
  expect(countPlaceholders('SELECT $2, $1, $2')).toBe(2);
});

test('vị trí theo ký tự đổi ra vị trí trong chuỗi', () => {
  expect(offsetOf('😀 SELECT', 2)).toBe(3);
});

test('tên bảng lấy từ tên file, gọi được trong SQL mà không trùng', () => {
  expect(freeSourceName('Khách hàng (2).csv', [])).toBe('Khách_hàng_2');
  expect(freeSourceName('2026-03.csv', [])).toBe('data_2026_03');
  expect(freeSourceName('khach.csv', ['Khach'])).toBe('khach_2');
  expect(freeViewName('New view', ['new view'])).toBe('New view 2');
});
