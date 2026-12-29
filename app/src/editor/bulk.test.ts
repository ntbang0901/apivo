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

describe('editing a table as text', () => {
  it('a round trip loses nothing', () => {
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

  it('keeps the description of the row with the same name when values and order change', () => {
    const old = [row('a', '1', { description: 'A' }), row('b', '2', { description: 'B' })];
    expect(read('b: 3\na: 1\nc: 4', old).map(({ description }) => description)).toEqual([
      'B',
      'A',
      '',
    ]);
  });

  it('drops blank rows', () => {
    expect(write([row('', ''), row('a', '')])).toBe('a: ');
    expect(read('\n a :  1 \n\n', [])).toEqual([row('a', '1')]);
  });
});

describe('rowsFromPaste', () => {
  it('accepts several name: value lines', () => {
    expect(rowsFromPaste('A: 1\nB: 2')).toEqual([row('A', '1'), row('B', '2')]);
  });

  it('accepts two columns copied from a spreadsheet', () => {
    expect(rowsFromPaste('A\t1\tghi chú\nB\t2')).toEqual([
      row('A', '1', { description: 'ghi chú' }),
      row('B', '2'),
    ]);
  });

  it('ordinary text is left to the input', () => {
    expect(rowsFromPaste('Content-Type')).toBeNull();
    expect(rowsFromPaste('một câu\nhai rows')).toBeNull();
    expect(rowsFromPaste('A: 1')).toBeNull();
  });
});
