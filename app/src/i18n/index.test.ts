import { afterEach, describe, expect, it } from 'vitest';
import { addVietnamese, sentence, setLanguage, t } from '.';

afterEach(() => setLanguage('en'));

describe('chữ trên màn hình', () => {
  it('điền giá trị vào chỗ trống, chỗ nào thiếu thì để nguyên', () => {
    expect(t('Xóa {name} và {other}', { name: '$&' })).toBe('Xóa $& và {other}');
  });

  it('hai ngoặc là biến của người dùng, ba ngoặc là tên biến được điền vào', () => {
    expect(t('Gõ {{name}} hoặc {{{name}}}', { name: 'token' })).toBe('Gõ {{name}} hoặc {{token}}');
  });

  it('tiếng Anh chọn số ít hay số nhiều theo con số', () => {
    addVietnamese({ '{count} con mèo': '{count} {count:cat|cats}' });
    setLanguage('en');
    const say = (count: number) => t('{count} con mèo', { count });
    expect([0, 1, 2].map(say)).toEqual(['0 cats', '1 cat', '2 cats']);
  });

  it('lời phân biệt hai nghĩa của một câu chỉ để tra bản dịch, không hiện ra', () => {
    addVietnamese({ 'Vỏ§của quả': 'Peel', 'Vỏ§của ốc': 'Shell' });
    expect(t('Vỏ§của quả')).toBe('Vỏ');
    setLanguage('en');
    expect([t('Vỏ§của quả'), t('Vỏ§của ốc'), t('Vỏ§chưa dịch')]).toEqual(['Peel', 'Shell', 'Vỏ']);
  });

  it('viết hoa chữ đầu của câu báo, trừ tên riêng của máy', () => {
    expect(sentence('không ghi được file')).toBe('Không ghi được file');
    expect(sentence('đã hết giờ, thử lại')).toBe('Đã hết giờ, thử lại');
    expect(sentence('request.send: thiếu url')).toBe('request.send: thiếu url');
    expect(sentence('/tmp/a không mở được')).toBe('/tmp/a không mở được');
  });
});
