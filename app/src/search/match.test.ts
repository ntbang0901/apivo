import { describe, expect, it } from 'vitest';
import { fold, score } from './match';

describe('fold', () => {
  it('bỏ dấu tiếng Việt và chữ hoa', () => {
    expect(fold('Đăng nhập Hệ Thống')).toBe('dang nhap he thong');
  });
});

describe('score', () => {
  const best = (query: string, names: string[]) =>
    names
      .map((name) => ({ name, points: score(query, name) }))
      .filter(({ points }) => points > 0)
      .toSorted((a, b) => b.points - a.points)
      .map(({ name }) => name);

  it('tìm được khi gõ không dấu', () => {
    expect(best('dang nhap', ['Đăng nhập', 'Đăng xuất'])).toEqual(['Đăng nhập']);
  });

  it('tên bắt đầu bằng từ đang gõ đứng trước, rồi tới đầu một từ, rồi tới giữa từ', () => {
    expect(best('user', ['Superuser', 'Create user', 'User list'])).toEqual([
      'User list',
      'Create user',
      'Superuser',
    ]);
  });

  it('mọi từ đều phải có mặt, ở tên hoặc ở chi tiết', () => {
    expect(score('users get', 'Get one', '/api/users/1')).toBeGreaterThan(0);
    expect(score('users delete', 'Get one', '/api/users/1')).toBe(0);
  });

  it('nhận cả chữ viết tắt', () => {
    expect(score('crusr', 'Create user')).toBeGreaterThan(0);
  });

  it('các chữ nằm rải rác khắp một câu dài thì không phải là khớp', () => {
    expect(score('users', 'Cho request gửi file nằm ngoài workspace')).toBe(0);
    expect(score('nen toi', 'Số lần chuyển hướng tối đa')).toBe(0);
    expect(score('dnhap', 'Không được, Đăng nhập')).toBeGreaterThan(0);
  });

  it('chữ đầu của các từ đứng trên chữ nằm giữa từ', () => {
    expect(best('ds sach', ['Tìm sách trong kho đã sửa', 'Danh sách sách', 'Cads sách'])).toEqual([
      'Danh sách sách',
      'Tìm sách trong kho đã sửa',
      'Cads sách',
    ]);
  });

  it('không vỡ khi gõ ký tự đặc biệt', () => {
    expect(score('{{base}}/a?b=(', 'x {{base}}/a?b=(1)')).toBeGreaterThan(0);
  });
});
