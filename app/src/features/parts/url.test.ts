import { describe, expect, it } from 'vitest';
import type { Field } from '@/engine/api';
import { blankField } from '@/state/blank';
import { readUrl, showUrl, splitQuery } from './url';

const row = (name: string, value: string | null = '', extra: Partial<Field> = {}) =>
  blankField({ name, value, ...extra });
const empty = { url: '', params: [], pathParams: [] };
const names = (rows: Field[]) => rows.map(({ name }) => name);

describe('typing in the address bar', () => {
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
  ])('%s shows back exactly as typed', (text) => {
    expect(showUrl(readUrl(text, empty))).toBe(text);
  });

  it('splits params out of the address', () => {
    const { url, params } = readUrl('https://a.test/x?a=1&b&c={{d}}#h', empty);
    expect(url).toBe('https://a.test/x#h');
    expect(params).toEqual([row('a', '1'), row('b', null), row('c', '{{d}}')]);
  });

  it('drops leading spaces on paste', () => {
    expect(readUrl('  https://a.test', empty).url).toBe('https://a.test');
  });

  it("keeps disabled rows in place, and other rows' descriptions", () => {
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

  it('renaming a param carries its description', () => {
    const params = [row('page', '1', { description: 'Trang' })];
    const [renamed] = readUrl('https://a.test?pages=1', { ...empty, params }).params;
    expect(renamed).toMatchObject({ name: 'pages', description: 'Trang' });
  });
});

describe('params edited in the table', () => {
  it('separators in values are encoded so they do not become another param', () => {
    const params = [row('a&b', 'c&d=e#f'), row('{{x&y}}', '{{z#}}')];
    expect(showUrl({ url: 'https://a.test', params })).toBe(
      'https://a.test?a%26b=c%26d=e%23f&{{x&y}}={{z#}}',
    );
  });

  it('disabled rows do not show in the URL', () => {
    const params = [row('a', '1', { enabled: false })];
    expect(showUrl({ url: 'https://a.test', params })).toBe('https://a.test');
  });
});

describe(':name segments in the path', () => {
  const read = (text: string, pathParams: Field[] = []) =>
    readUrl(text, { ...empty, pathParams }).pathParams;

  it('one row per name, not mistaking the port or scheme', () => {
    expect(names(read('https://a.test:8080/:org/u/:id/:id?x=:y'))).toEqual(['org', 'id']);
    expect(names(read('{{base}}/u/:id'))).toEqual(['id']);
    expect(names(read('a.test/:'))).toEqual([]);
    expect(names(read('a.test/files/:id.json'))).toEqual(['id']);
  });

  it('keeps values while editing other parts of the URL, and on rename', () => {
    const old = [row('org', 'acme'), row('id', '7')];
    expect(read('https://a.test/v2/:org/:id', old)).toEqual(old);
    expect(read('https://a.test/:org/:userId', old)[1]).toMatchObject({
      name: 'userId',
      value: '7',
    });
    expect(read('https://a.test/:id', old)).toEqual([row('id', '7')]);
  });
});

it("a query already inside a file's url still becomes table rows, and the address shows unchanged", () => {
  const doc = { url: 'https://a.test/x?q=1&q={{a&b}}#h', params: [] };
  const split = splitQuery(doc);
  expect(split.url).toBe('https://a.test/x#h');
  expect(split.params.map(({ name, value }) => [name, value])).toEqual([
    ['q', '1'],
    ['q', '{{a&b}}'],
  ]);
  expect(showUrl(split)).toBe(showUrl(doc));
});
