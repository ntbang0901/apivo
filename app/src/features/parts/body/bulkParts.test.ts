import { describe, expect, it } from 'vitest';
import { blankPart } from '@/state/blank';
import { partsAsText } from './bulkParts';

const { write, read } = partsAsText;

describe('form-data as text', () => {
  it('text written like other tables, files start with @', () => {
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

  it('a round trip loses nothing, including what the text does not show', () => {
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

  it('changing a text row into a file keeps the description and Content-Type', () => {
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
