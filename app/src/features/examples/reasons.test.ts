import { describe, expect, it } from 'vitest';
import { readStatus, showStatus } from './reasons';

describe('a status code typed into one field', () => {
  it.each([
    ['404', { status: 404, reason: 'Not Found' }],
    ['404 Hết hàng', { status: 404, reason: 'Hết hàng' }],
    ['  201   Created ', { status: 201, reason: 'Created' }],
    ['299', { status: 299, reason: '' }],
    ['', { status: 0, reason: '' }],
    ['OK', { status: 0, reason: 'OK' }],
    ['404 Không có 🐸', { status: 404, reason: 'Không có 🐸' }],
    ['2000', null],
    ['4', null],
    ['20 0', null],
    ['099', null],
  ])('%s', (text, expected) => {
    expect(readStatus(text)).toEqual(expected);
  });

  it('without a code only the name shows', () => {
    expect(showStatus({ status: 0, reason: '' })).toBe('');
    expect(showStatus({ status: 200, reason: 'OK' })).toBe('200 OK');
  });
});
