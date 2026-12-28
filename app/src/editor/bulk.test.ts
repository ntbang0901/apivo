import { describe, expect, it } from 'vitest';
import type { Field } from '@/engine/api';
import { fieldsAsText, rowsFromPaste } from './bulk';

const { write, read } = fieldsAsText;

const row = (name: string, value: string | null, extra: Partial<Field> = {}): Field => ({
  name,
  value,
  description: '',
  enabled: true,
  ...extra,
});

describe('sửa bảng dưới dạng chữ', () => {
  it('đi và về không mất gì', () => {
    const rows = [
      row('Accept', 'application/json'),
      row('X-Off', 'a: b', { enabled: false }),
      row(':authority', 'x'),
      row('debug', null),
      row('note', 'hai\ndòng', { description: 'giữ lại' }),
      row('path', `${String.raw`C:\temp\new\\n`}\\\n`),
    ];
    expect(read(write(rows), rows)).toEqual(rows);
  });

  it('giữ mô tả của dòng cùng tên khi đổi giá trị và thứ tự', () => {
    const old = [row('a', '1', { description: 'A' }), row('b', '2', { description: 'B' })];
    expect(read('b: 3\na: 1\nc: 4', old).map(({ description }) => description)).toEqual([
      'B',
      'A',
      '',
    ]);
  });

  it('bỏ dòng trống', () => {
    expect(write([row('', ''), row('a', '')])).toBe('a: ');
    expect(read('\n a :  1 \n\n', [])).toEqual([row('a', '1')]);
  });
});

describe('rowsFromPaste', () => {
  it('nhận nhiều dòng tên: giá trị', () => {
    expect(rowsFromPaste('A: 1\nB: 2')).toEqual([row('A', '1'), row('B', '2')]);
  });

  it('nhận hai cột chép từ bảng tính', () => {
    expect(rowsFromPaste('A\t1\tghi chú\nB\t2')).toEqual([
      row('A', '1', { description: 'ghi chú' }),
      row('B', '2'),
    ]);
  });

  it('chữ bình thường thì để ô nhập tự lo', () => {
    expect(rowsFromPaste('Content-Type')).toBeNull();
    expect(rowsFromPaste('một câu\nhai rows')).toBeNull();
    expect(rowsFromPaste('A: 1')).toBeNull();
  });
});
