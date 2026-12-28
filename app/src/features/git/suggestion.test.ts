import { describe, expect, it } from 'vitest';
import type { FileChange } from '@/engine/api';
import { grouped, pathIn } from './groups';
import { suggestion } from './suggestion';

const change = (name: string, extra: Partial<FileChange> = {}): FileChange => ({
  key: name,
  item: name,
  kind: 'request',
  name,
  method: 'GET',
  trail: ['Cửa hàng'],
  action: 'changed',
  own: true,
  paths: [],
  parts: [],
  broken: false,
  unreadable: false,
  ...extra,
});

describe('lời commit gợi ý', () => {
  it('một mục thì gọi tên, nhiều mục thì đếm và kèm collection chung', () => {
    expect(suggestion([])).toBe('');
    expect(suggestion([change('Tạo đơn', { action: 'added' })])).toBe('Add Tạo đơn');
    expect(suggestion([change('A'), change('B')])).toBe('Update 2 items in Cửa hàng');
    expect(suggestion([change('A'), change('B', { action: 'removed', trail: ['Kho'] })])).toBe(
      'Update 2 items',
    );
  });
});

describe('gom mục đổi', () => {
  it('theo collection, môi trường riêng, file khác đứng cuối', () => {
    const groups = grouped([
      change('main.py', { own: false, kind: null, item: null, trail: [] }),
      change('Tạo đơn'),
      change('Thử', { kind: 'environment', trail: [] }),
    ]);
    expect(groups.map(({ name }) => name)).toEqual([
      'Cửa hàng',
      'Environments',
      'Other files in the folder',
    ]);
  });

  it('đường của folder không lặp lại chính tên nó', () => {
    const trail = ['Cửa hàng', 'Đơn', 'Cũ'];
    expect(pathIn(change('x', { trail }))).toBe('Đơn / Cũ');
    expect(pathIn(change('Cũ', { trail, kind: 'folder' }))).toBe('Đơn');
  });
});
