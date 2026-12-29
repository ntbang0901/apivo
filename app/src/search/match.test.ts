import { describe, expect, it } from 'vitest';
import { fold, score, spanOf } from './match';

describe('fold', () => {
  it('strips Vietnamese accents and capitals', () => {
    expect(fold('Đăng nhập Hệ Thống')).toBe('dang nhap he thong');
  });
});

describe('spanOf', () => {
  const found = (wanted: string, text: string) => {
    const span = spanOf(wanted, text);
    return span && text.slice(...span);
  };

  it('points at the match in the original text despite case or accents', () => {
    expect(found('khach', 'https://a.vn/Khách/1')).toBe('Khách');
    expect(found('DƠN', 'https://a.vn/🦗/đơn')).toBe('đơn');
    // Accents standing as separate characters go with their letter.
    expect(found('kha', 'Kha\u0301ch')).toBe('Kha\u0301');
    expect(found('ch', 'Kha\u0301ch')).toBe('ch');
  });

  it('returns null when nothing matches or nothing is searched', () => {
    expect(spanOf('x', 'abc')).toBeNull();
    expect(spanOf('', 'abc')).toBeNull();
  });
});

describe('score', () => {
  const best = (query: string, names: string[]) =>
    names
      .map((name) => ({ name, points: score(query, name) }))
      .filter(({ points }) => points > 0)
      .toSorted((a, b) => b.points - a.points)
      .map(({ name }) => name);

  it('finds text typed without accents', () => {
    expect(best('dang nhap', ['Đăng nhập', 'Đăng xuất'])).toEqual(['Đăng nhập']);
  });

  it('names starting with the query come first, then word starts, then mid-word', () => {
    expect(best('user', ['Superuser', 'Create user', 'User list'])).toEqual([
      'User list',
      'Create user',
      'Superuser',
    ]);
  });

  it('every word must be present, in the name or the details', () => {
    expect(score('users get', 'Get one', '/api/users/1')).toBeGreaterThan(0);
    expect(score('users delete', 'Get one', '/api/users/1')).toBe(0);
  });

  it('accepts abbreviations too', () => {
    expect(score('crusr', 'Create user')).toBeGreaterThan(0);
  });

  it('letters scattered across a long sentence are not a match', () => {
    expect(score('users', 'Cho request gửi file nằm ngoài workspace')).toBe(0);
    expect(score('nen toi', 'Most redirects to follow')).toBe(0);
    expect(score('dnhap', 'Không được, Đăng nhập')).toBeGreaterThan(0);
  });

  it('initials of words rank above letters inside a word', () => {
    expect(best('ds sach', ['Tìm sách trong kho đã sửa', 'Danh sách sách', 'Cads sách'])).toEqual([
      'Danh sách sách',
      'Tìm sách trong kho đã sửa',
      'Cads sách',
    ]);
  });

  it('does not break on special characters', () => {
    expect(score('{{base}}/a?b=(', 'x {{base}}/a?b=(1)')).toBeGreaterThan(0);
  });
});
