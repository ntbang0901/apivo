import { describe, expect, it } from 'vitest';
import { blankPart } from '@/state/blank';
import { partsAsText } from './bulkParts';

const { write, read } = partsAsText;

describe('form-data dưới dạng chữ', () => {
  it('chữ viết như mọi bảng khác, file có @ ở đầu', () => {
    const parts = [
      blankPart({ name: 'title', value: 'Số đỏ' }),
      blankPart({ name: 'cover', type: 'file', files: ['anh/bia.png', 'anh/sau.png'] }),
      blankPart({ name: 'note', value: 'hai\ndòng', enabled: false }),
    ];
    expect(write(parts)).toBe(
      'title: Số đỏ\ncover: @anh/bia.png, @anh/sau.png\n// note: hai\\ndòng',
    );
    expect(read(write(parts), [])).toEqual(parts);
  });

  it('đi và về không mất gì, kể cả những thứ không hiện trong chữ', () => {
    const parts = [
      blankPart({ name: 'a', type: 'file', files: ['x, y.png', 'có "ngoặc".png', ' đầu trống'] }),
      blankPart({ name: 'b', type: 'file' }),
      blankPart({ name: 'c', value: '@không phải file' }),
      blankPart({ name: 'd', value: '\\@đã có gạch' }),
      blankPart({
        name: 'e',
        type: 'file',
        files: ['a.bin'],
        value: 'chữ cũ',
        contentType: 'image/png',
        fileName: 'b.bin',
        description: 'ảnh bìa',
      }),
    ];
    expect(read(write(parts), parts)).toEqual(parts);
  });

  it('đổi một dòng chữ thành file thì giữ mô tả và Content-Type', () => {
    const old = [blankPart({ name: 'a', value: '1', description: 'A', contentType: 'x/y' })];
    expect(read('a: @b.png', old)).toEqual([
      blankPart({
        name: 'a',
        type: 'file',
        files: ['b.png'],
        value: '1',
        description: 'A',
        contentType: 'x/y',
      }),
    ]);
  });
});
