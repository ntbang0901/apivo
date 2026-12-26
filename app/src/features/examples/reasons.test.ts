import { describe, expect, it } from 'vitest';
import { readStatus, showStatus } from './reasons';

describe('mã trạng thái gõ trong một ô', () => {
  it.each([
    ['404', { status: 404, reason: 'Not Found' }],
    ['404 Hết hàng', { status: 404, reason: 'Hết hàng' }],
    ['  201   Created ', { status: 201, reason: 'Created' }],
    ['299', { status: 299, reason: '' }],
    ['', { status: 0, reason: '' }],
    ['OK', { status: 0, reason: 'OK' }],
  ])('%s', (text, expected) => {
    expect(readStatus(text)).toEqual(expected);
  });

  it('chưa ghi mã thì chỉ hiện tên', () => {
    expect(showStatus({ status: 0, reason: '' })).toBe('');
    expect(showStatus({ status: 200, reason: 'OK' })).toBe('200 OK');
  });
});
