import { describe, expect, it } from 'vitest';
import { sentence, t } from '.';

describe('chữ trên màn hình', () => {
  it('điền giá trị vào chỗ trống, chỗ nào thiếu thì để nguyên', () => {
    expect(t('Xóa {name} và {other}', { name: '$&' })).toBe('Xóa $& và {other}');
  });

  it('viết hoa chữ đầu của câu báo, trừ tên riêng của máy', () => {
    expect(sentence('không ghi được file')).toBe('Không ghi được file');
    expect(sentence('đã hết giờ, thử lại')).toBe('Đã hết giờ, thử lại');
    expect(sentence('request.send: thiếu url')).toBe('request.send: thiếu url');
    expect(sentence('/tmp/a không mở được')).toBe('/tmp/a không mở được');
  });
});
