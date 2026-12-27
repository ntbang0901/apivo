import { expect, it } from 'vitest';
import { blankField } from '@/state/blank';
import { readPathParams } from '../parts/url';
import { recallPaths } from './pathMemory';

const filled = [blankField({ name: 'id', value: '42', description: 'Mã sách' })];

it('xóa đoạn rồi gõ lại đúng tên thì giá trị còn đó', () => {
  let rows = filled;
  for (const url of ['/books/', '/books/:', '/books/:i', '/books/:id']) {
    rows = recallPaths('a', rows, readPathParams(url, rows));
  }
  expect(rows).toEqual(filled);
});

it('request khác không lấy được giá trị đã nhớ', () => {
  recallPaths('b', filled, []);
  expect(recallPaths('c', [], readPathParams('/x/:id', []))[0]?.value).toBe('');
});

it('đã tự xóa giá trị thì sửa chỗ khác của địa chỉ không làm nó hiện lại', () => {
  recallPaths('d', filled, []);
  const back = recallPaths('d', [], readPathParams('/x/:id', []));
  expect(back[0]?.value).toBe('42');
  const cleared = back.map((row) => ({ ...row, value: '' }));
  const next = recallPaths('d', cleared, readPathParams('/x/:id/y', cleared));
  expect(next[0]?.value).toBe('');
});
