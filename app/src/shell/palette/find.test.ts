import { describe, expect, it } from 'vitest';
import { prepare } from '@/search/match';
import { pathOf } from './address';
import type { Entry } from './entries';
import { find, split } from './find';

const entry = (title: string, change: Partial<Entry> = {}): Entry => {
  const detail = change.detail ?? '';
  return {
    key: title,
    kind: 'request',
    title,
    detail,
    picture: () => null,
    action: 'Mở',
    text: prepare(title, detail),
    ...change,
  };
};
const request = (title: string, url: string, tags: string[] = []) =>
  entry(title, { detail: url, path: pathOf(url), tags });
const names = (query: string, pool: Entry[], recent?: string[]) =>
  find(query, pool, recent).flatMap(({ entries }) => entries.map(({ title }) => title));

const books = request('Danh sách sách', '{{host}}/v1/books', ['kho']);
const book = request('Xem một cuốn', '{{host}}/v1/books/:id?full=1', ['kho', 'đọc']);
const login = request('Đăng nhập', 'https://auth.test/login');

describe('what the command palette finds', () => {
  it('abbreviations without accents still find the right name', () => {
    expect(names('ds sach', [login, book, books])).toEqual(['Danh sách sách']);
    expect(names('dang nhap', [books, login])).toEqual(['Đăng nhập']);
  });

  it('name matches come before path matches, and recently used before equal ones', () => {
    const named = entry('Sửa login', { key: 'a' });
    expect(names('login', [login, named])).toEqual(['Sửa login', 'Đăng nhập']);
    const other = entry('Tạo login', { key: 'b' });
    expect(names('login', [named, other], ['b'])).toEqual(['Tạo login', 'Sửa login']);
  });

  it('scattered matches do not push in when there are clear ones', () => {
    const vague = entry('Báo cáo khác cho sổ');
    expect(names('bck', [vague])).toEqual([vague.title]);
    expect(names('kho', [vague, entry('Kho')])).toEqual(['Kho']);
  });

  it('before typing, recently used comes first and is not repeated in groups below', () => {
    const groups = find('', [books, login], [login.key]);
    expect(groups.map(({ title, entries }) => [title, entries.length])).toEqual([
      ['Recent', 1],
      ['Requests', 1],
    ]);
  });

  it('the / prefix searches by API path, real numbers matching parameters too', () => {
    expect(names('/v1/books', [book, books, login])).toEqual(['Danh sách sách', 'Xem một cuốn']);
    expect(names('/v1/books/42', [book, books])).toEqual(['Xem một cuốn']);
    expect(names('/books', [books, login])).toEqual(['Danh sách sách']);
    expect(names('/khong-co', [books, login])).toEqual([]);
  });

  it('the # prefix searches by tag, later words narrowing by name', () => {
    expect(names('#', [books, book, login])).toEqual(['Danh sách sách', 'Xem một cuốn']);
    expect(names('#doc', [books, book])).toEqual(['Xem một cuốn']);
    expect(names('#kho danh', [books, book])).toEqual(['Danh sách sách']);
  });

  it('splits off a leading narrowing prefix', () => {
    expect(split('> lưu ')).toEqual({ prefix: '>', text: 'lưu' });
    expect(split(' lưu')).toEqual({ prefix: null, text: 'lưu' });
  });

  it('5,000 requests still answer within one frame', () => {
    const pool = Array.from({ length: 5000 }, (_, index) =>
      request(`Đơn hàng số ${index} của khách`, `{{host}}/v1/orders/${index}/items`),
    );
    const times = ['d', 'do', 'don', 'don h', 'don ha', 'don hang 49', '/v1/orders/4999', 'zq'].map(
      (query) => {
        const from = performance.now();
        find(query, pool);
        return performance.now() - from;
      },
    );
    expect(times.toSorted((a, b) => a - b)[times.length / 2]).toBeLessThan(16);
  });
});

describe('words that are not on the row', () => {
  const save = { ...entry('Lưu'), also: prepare('Save') };
  const language = { ...entry('Language'), also: prepare('language ngôn ngữ') };

  it('the English name finds a command, below rows that show the word', () => {
    expect(names('save', [save, entry('Autosave')])).toEqual(['Autosave', 'Lưu']);
    expect(names('ngon ngu', [language, save])).toEqual(['Language']);
  });

  it('scattered letters in them do not count', () => {
    expect(names('se', [save])).toEqual([]);
  });
});
