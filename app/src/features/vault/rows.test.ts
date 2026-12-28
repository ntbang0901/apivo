import { describe, expect, it } from 'vitest';
import type { VaultItemView } from '@/engine/api';
import { domainsIn, freeName, nextOrder, type Order, shownItems } from './rows';

const item = (name: string, extra: Partial<VaultItemView> = {}): VaultItemView => ({
  id: name,
  name,
  note: '',
  domains: [],
  enabled: true,
  hasValue: true,
  usedAt: null,
  updatedAt: 0,
  store: null,
  place: null,
  storeName: null,
  fetchedAt: null,
  ...extra,
});

const items = [
  item('Khóa 10', { usedAt: 300, note: 'thanh toán' }),
  item('khóa 2', { usedAt: 900, domains: ['api.vi-du.vn'] }),
  item('Ảnh', { hasValue: false }),
  item('Đăng nhập', { enabled: false }),
];
const names = (query: string, show: 'all' | 'empty' | 'off' = 'all', order?: Order) =>
  shownItems(items, { query, show, order: order ?? { by: 'name', down: false } }).map(
    ({ name }) => name,
  );

describe('các mục hiện trên trang két', () => {
  it('xếp theo chữ cái tiếng Việt, số thì theo giá trị', () => {
    expect(names('')).toEqual(['Ảnh', 'Đăng nhập', 'khóa 2', 'Khóa 10']);
  });

  it('mới dùng đứng trước, chưa dùng lần nào thì đứng cuối', () => {
    expect(names('', 'all', { by: 'usedAt', down: true })).toEqual([
      'khóa 2',
      'Khóa 10',
      'Ảnh',
      'Đăng nhập',
    ]);
  });

  it('tìm được không cần dấu, trong cả ghi chú và máy được phép', () => {
    expect(names('dang nhap')).toEqual(['Đăng nhập']);
    expect(names('thanh toan')).toEqual(['Khóa 10']);
    expect(names('vi-du')).toEqual(['khóa 2']);
  });

  it('lọc ra mục còn trống và mục đang tắt', () => {
    expect(names('', 'empty')).toEqual(['Ảnh']);
    expect(names('', 'off')).toEqual(['Đăng nhập']);
  });

  it('bấm lại cùng một cột thì đảo chiều', () => {
    const first = nextOrder({ by: 'name', down: false }, 'usedAt');
    expect(first).toEqual({ by: 'usedAt', down: true });
    expect(nextOrder(first, 'usedAt')).toEqual({ by: 'usedAt', down: false });
  });
});

it('máy được phép viết mỗi dòng một máy, hoặc cách nhau bằng dấu phẩy', () => {
  expect(domainsIn(' a.test, *.b.test\n\nc.test:81 ;')).toEqual([
    'a.test',
    '*.b.test',
    'c.test:81',
  ]);
});

it('tên gợi ý đã có trong két thì thêm số, để người dùng không phải tự đổi', () => {
  expect(freeName('token', items)).toBe('token');
  expect(freeName('Ảnh', items)).toBe('Ảnh 2');
  expect(freeName('Ảnh', [...items, item('Ảnh 2')])).toBe('Ảnh 3');
});
