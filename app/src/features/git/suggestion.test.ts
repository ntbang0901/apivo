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

describe('the suggested commit message', () => {
  it('one item is named, several are counted with their common collection', () => {
    expect(suggestion([])).toBe('');
    expect(suggestion([change('Tạo đơn', { action: 'added' })])).toBe('Add Tạo đơn');
    expect(suggestion([change('A'), change('B')])).toBe('Update 2 items in Cửa hàng');
    expect(suggestion([change('A'), change('B', { action: 'removed', trail: ['Kho'] })])).toBe(
      'Update 2 items',
    );
  });
});

describe('grouping changed items', () => {
  it('by collection, environments on their own, other files last', () => {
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

  it('a folder path does not repeat its own name', () => {
    const trail = ['Cửa hàng', 'Đơn', 'Cũ'];
    expect(pathIn(change('x', { trail }))).toBe('Đơn / Cũ');
    expect(pathIn(change('Cũ', { trail, kind: 'folder' }))).toBe('Đơn');
  });
});
