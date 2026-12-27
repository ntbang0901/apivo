import { describe, expect, it } from 'vitest';
import type { Field } from '@/engine/api';
import { blankField } from '@/state/blank';
import { readUrl, showUrl, splitQuery } from './url';

const row = (name: string, value: string | null = '', extra: Partial<Field> = {}) =>
  blankField({ name, value, ...extra });
const empty = { url: '', params: [], pathParams: [] };
const names = (rows: Field[]) => rows.map(({ name }) => name);

describe('gõ vào ô địa chỉ', () => {
  it.each([
    'https://a.test',
    'https://a.test?',
    'https://a.test/x?a',
    'https://a.test/x?a=',
    'https://a.test/x?a=1&',
    'https://a.test/x?a=1&&b=2',
    'https://a.test/x?a=1=2',
    'https://a.test/x?a=1#phần',
    'https://a.test/x#h?a=1',
    '{{base}}/u?q={{a&b}}&{{c=d}}=1',
    '{{base?x}}/u',
    'a.test/x?a=1%26b',
  ])('%s hiện lại đúng như đã gõ', (text) => {
    expect(showUrl(readUrl(text, empty))).toBe(text);
  });

  it('tách param ra khỏi địa chỉ', () => {
    const { url, params } = readUrl('https://a.test/x?a=1&b&c={{d}}#h', empty);
    expect(url).toBe('https://a.test/x#h');
    expect(params).toEqual([row('a', '1'), row('b', null), row('c', '{{d}}')]);
  });

  it('bỏ khoảng trắng ở đầu khi dán', () => {
    expect(readUrl('  https://a.test', empty).url).toBe('https://a.test');
  });

  it('giữ dòng đang tắt ở đúng chỗ, và mô tả của các dòng khác', () => {
    const params = [
      row('a', '1', { description: 'A' }),
      row('off', 'x', { enabled: false }),
      row('b', '2', { description: 'B' }),
    ];
    const typed = readUrl('https://a.test?a=1&b=3&c=4', { ...empty, params }).params;
    expect(names(typed)).toEqual(['a', 'off', 'b', 'c']);
    expect(typed.map(({ description }) => description)).toEqual(['A', '', 'B', '']);
    expect(names(readUrl('https://a.test', { ...empty, params }).params)).toEqual(['off']);
  });

  it('đổi tên param thì mô tả đi theo', () => {
    const params = [row('page', '1', { description: 'Trang' })];
    const [renamed] = readUrl('https://a.test?pages=1', { ...empty, params }).params;
    expect(renamed).toMatchObject({ name: 'pages', description: 'Trang' });
  });
});

describe('param sửa trong bảng', () => {
  it('ký tự phân cách trong giá trị được mã hóa để không thành param khác', () => {
    const params = [row('a&b', 'c&d=e#f'), row('{{x&y}}', '{{z#}}')];
    expect(showUrl({ url: 'https://a.test', params })).toBe(
      'https://a.test?a%26b=c%26d=e%23f&{{x&y}}={{z#}}',
    );
  });

  it('dòng đang tắt không hiện trong URL', () => {
    const params = [row('a', '1', { enabled: false })];
    expect(showUrl({ url: 'https://a.test', params })).toBe('https://a.test');
  });
});

describe('các đoạn :tên trong đường dẫn', () => {
  const read = (text: string, pathParams: Field[] = []) =>
    readUrl(text, { ...empty, pathParams }).pathParams;

  it('mỗi tên một dòng, không nhầm với cổng và giao thức', () => {
    expect(names(read('https://a.test:8080/:org/u/:id/:id?x=:y'))).toEqual(['org', 'id']);
    expect(names(read('{{base}}/u/:id'))).toEqual(['id']);
    expect(names(read('a.test/:'))).toEqual([]);
    expect(names(read('a.test/files/:id.json'))).toEqual(['id']);
  });

  it('giữ giá trị khi sửa phần khác của URL, và khi đổi tên', () => {
    const old = [row('org', 'acme'), row('id', '7')];
    expect(read('https://a.test/v2/:org/:id', old)).toEqual(old);
    expect(read('https://a.test/:org/:userId', old)[1]).toMatchObject({
      name: 'userId',
      value: '7',
    });
    expect(read('https://a.test/:id', old)).toEqual([row('id', '7')]);
  });
});

it('query nằm sẵn trong url của file vẫn thành dòng của bảng, địa chỉ hiện ra không đổi', () => {
  const doc = { url: 'https://a.test/x?q=1&q={{a&b}}#h', params: [] };
  const split = splitQuery(doc);
  expect(split.url).toBe('https://a.test/x#h');
  expect(split.params.map(({ name, value }) => [name, value])).toEqual([
    ['q', '1'],
    ['q', '{{a&b}}'],
  ]);
  expect(showUrl(split)).toBe(showUrl(doc));
});
