import { describe, expect, it } from 'vitest';
import type { PartChange } from '@/engine/api';
import { describePart } from './describe';

const part = (extra: Partial<PartChange>): PartChange => ({
  part: 'headers',
  kind: 'changed',
  name: null,
  lines: null,
  ...extra,
});

describe('mô tả một phần đã đổi', () => {
  it('nói bằng tên người dùng thấy', () => {
    expect(describePart(part({ kind: 'added', name: 'X-Trace' }))).toBe('Header: thêm X-Trace');
    expect(describePart(part({ part: 'body', name: 'text', lines: 3 }))).toBe('Body: đổi 3 dòng');
    expect(describePart(part({ part: 'body', name: 'text' }))).toBe('Body: đổi nội dung');
    expect(describePart(part({ part: 'auth', kind: 'removed' }))).toBe('Xác thực: đã bỏ');
    expect(describePart(part({ part: 'x-la' }))).toBe('x-la: đã đổi');
  });
});
