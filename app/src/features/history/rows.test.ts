import { describe, expect, it } from 'vitest';
import type { HistoryEntry } from '@/engine/api';
import { entryOf } from '../../../tests/history';
import { momentOf } from '../parts/days';
import { nameOfEntry, rowsOf, shownAddress, splitAddress } from './rows';

const now = new Date(2026, 4, 20, 9, 0).getTime();
const sentAt = (id: number, ...when: [number, number, number, number, number]): HistoryEntry =>
  entryOf(id, { at: new Date(...when).getTime() });

describe('rowsOf', () => {
  it('gom theo ngày trên lịch chứ không theo 24 giờ', () => {
    const rows = rowsOf(
      [
        sentAt(6, 2026, 4, 20, 8, 59),
        sentAt(5, 2026, 4, 20, 0, 0),
        sentAt(4, 2026, 4, 19, 23, 59),
        sentAt(3, 2026, 4, 14, 12, 0),
        sentAt(2, 2026, 4, 13, 12, 0),
        sentAt(1, 2025, 4, 20, 12, 0),
      ],
      now,
    );
    expect(rows.map(({ title, entry }) => title ?? entry?.id)).toEqual([
      'Hôm nay',
      6,
      5,
      'Hôm qua',
      4,
      'Thứ Năm',
      3,
      '13 tháng 5',
      2,
      '20 tháng 5, 2025',
      1,
    ]);
  });

  it('đủ nhanh cho trăm nghìn lần gửi, và mỗi dòng có khóa riêng', () => {
    const many = Array.from({ length: 100_000 }, (_, index) =>
      entryOf(100_000 - index, { at: now - index * 60_000 }),
    );
    const rows = rowsOf(many, now);
    expect(new Set(rows.map(({ key }) => key)).size).toBe(rows.length);
  });
});

describe('địa chỉ', () => {
  it('bỏ phần giao thức để dành chỗ cho đường dẫn', () => {
    expect(shownAddress('https://a.test/x')).toBe('a.test/x');
    expect(shownAddress('http://localhost:80/x')).toBe('localhost:80/x');
    expect(shownAddress('{{host}}/x')).toBe('{{host}}/x');
  });

  it('hiện chữ có dấu, và chịu được địa chỉ mã hóa sai', () => {
    expect(shownAddress('https://a.test/s%C3%A1ch?q=%E2%9C%93')).toBe('a.test/sách?q=✓');
    expect(shownAddress('https://a.test/100%')).toBe('a.test/100%');
  });

  it('cắt địa chỉ quá dài', () => {
    expect(shownAddress(`https://a.test/${'x'.repeat(5000)}`)).toHaveLength(300);
  });

  it('tách ở đoạn cuối của đường dẫn, dấu gạch chéo trong query không tính', () => {
    expect(splitAddress('a.test/v1/orders?next=/a/b')).toEqual(['a.test/v1', '/orders?next=/a/b']);
    expect(splitAddress('a.test/v1/orders/')).toEqual(['a.test/v1', '/orders/']);
    expect(splitAddress('a.test/')).toEqual(['a.test/', '']);
    expect(splitAddress('a.test')).toEqual(['a.test', '']);
    expect(splitAddress('')).toEqual(['', '']);
  });
});

describe('tên của lần gửi', () => {
  it('chưa đặt tên thì bỏ trống, dù tên mặc định được tạo lúc app dùng ngôn ngữ nào', () => {
    expect(nameOfEntry(entryOf(1, { name: 'Request mới' }))).toBe('');
    expect(nameOfEntry(entryOf(1, { name: 'New request' }))).toBe('');
    expect(nameOfEntry(entryOf(1, { name: 'Đơn hàng' }))).toBe('Đơn hàng');
  });
});

describe('momentOf', () => {
  it('đọc được trong một câu', () => {
    expect(momentOf(new Date(2026, 4, 19, 14, 5).getTime(), now)).toBe('14:05 hôm qua');
    expect(momentOf(new Date(2026, 4, 2, 14, 5).getTime(), now)).toBe('14:05 ngày 2 tháng 5');
  });
});
