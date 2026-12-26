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

describe('bảng lệnh tìm gì', () => {
  it('gõ tắt và không dấu vẫn ra đúng tên', () => {
    expect(names('ds sach', [login, book, books])).toEqual(['Danh sách sách']);
    expect(names('dang nhap', [books, login])).toEqual(['Đăng nhập']);
  });

  it('khớp tên đứng trước khớp đường dẫn, thứ vừa dùng đứng trước thứ khớp ngang nó', () => {
    const named = entry('Sửa login', { key: 'a' });
    expect(names('login', [login, named])).toEqual(['Sửa login', 'Đăng nhập']);
    const other = entry('Tạo login', { key: 'b' });
    expect(names('login', [named, other], ['b'])).toEqual(['Tạo login', 'Sửa login']);
  });

  it('dòng chỉ khớp rải rác không chen vào khi có dòng khớp rõ', () => {
    const vague = entry('Báo cáo khác cho sổ');
    expect(names('bck', [vague])).toEqual([vague.title]);
    expect(names('kho', [vague, entry('Kho')])).toEqual(['Kho']);
  });

  it('chưa gõ gì thì thứ vừa dùng đứng đầu và không lặp lại ở nhóm dưới', () => {
    const groups = find('', [books, login], [login.key]);
    expect(groups.map(({ title, entries }) => [title, entries.length])).toEqual([
      ['Gần đây', 1],
      ['Request', 1],
    ]);
  });

  it('dấu / tìm theo đường dẫn API, số thật cũng khớp với tham số', () => {
    expect(names('/v1/books', [book, books, login])).toEqual(['Danh sách sách', 'Xem một cuốn']);
    expect(names('/v1/books/42', [book, books])).toEqual(['Xem một cuốn']);
    expect(names('/books', [books, login])).toEqual(['Danh sách sách']);
    expect(names('/khong-co', [books, login])).toEqual([]);
  });

  it('dấu # tìm theo nhãn, từ sau thu hẹp theo tên', () => {
    expect(names('#', [books, book, login])).toEqual(['Danh sách sách', 'Xem một cuốn']);
    expect(names('#doc', [books, book])).toEqual(['Xem một cuốn']);
    expect(names('#kho danh', [books, book])).toEqual(['Danh sách sách']);
  });

  it('tách được ký tự thu hẹp ở đầu', () => {
    expect(split('> lưu ')).toEqual({ prefix: '>', text: 'lưu' });
    expect(split(' lưu')).toEqual({ prefix: null, text: 'lưu' });
  });

  it('5.000 request vẫn trả lời trong một khung hình', () => {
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
