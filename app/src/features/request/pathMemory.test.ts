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
