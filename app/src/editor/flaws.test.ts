import { describe, expect, it } from 'vitest';
import { headerNameFlaw, headerValueFlaw, hiddenFlaw, urlFlaw } from './flaws';

describe('ký tự không thấy được', () => {
  it('nói rõ là gì, ở đâu, và sửa hộ được', () => {
    expect(hiddenFlaw('a\u200bb\u00a0c')).toEqual({
      from: 1,
      to: 2,
      text: 'Có ký tự vô hình U+200B ở vị trí 2.',
      fixed: 'ab c',
    });
  });

  it.each(['xin chào', '👩‍👩‍👧 nhà', 'می‌خواهم', 'a\tb', '', '{{ biến\u00a0lạ }}'])(
    'chữ bình thường %j không bị bắt lỗi',
    (text) => {
      expect(hiddenFlaw(text)).toBeNull();
    },
  );
});

describe('tên header', () => {
  it.each([
    ['Content Type', 'Tên header không được có dấu cách, ở vị trí 8.', 'Content-Type'],
    ['Accept:', 'Tên header không được có “:”, ở vị trí 7.', 'Accept'],
    [' X\u200b-A', 'Tên header không được có ký tự vô hình U+200B, ở vị trí 3.', 'X-A'],
    ['X-Tên', 'Tên header không được có “ê”, ở vị trí 4.', null],
    ['X🙂', 'Tên header không được có “🙂”, ở vị trí 2.', null],
    ['X(y)', 'Tên header không được có “(”, ở vị trí 2.', null],
  ])('%j', (name, text, fixed) => {
    expect(headerNameFlaw(name)).toMatchObject({ text, fixed });
  });

  it.each(['X-Id_1', ' Accept ', '{{tên header}}', 'X-{{a b}}', ''])('%j dùng được', (name) => {
    expect(headerNameFlaw(name)).toBeNull();
  });
});

it('giá trị header có xuống dòng thì không gửi được', () => {
  const flaw = headerValueFlaw('a\r\n b');
  expect(flaw?.text).toBe('Giá trị header có chỗ xuống dòng ở vị trí 2 nên không gửi được.');
  expect(flaw?.fixed).toBe('a b');
  expect(headerValueFlaw('Bearer {{token}}')).toBeNull();
});

it('giá trị header có chữ ngoài bảng Latin-1 thì nhắc, không tự sửa', () => {
  expect(headerValueFlaw('Tiếng Việt')).toMatchObject({ from: 2, fixed: null });
  expect(headerValueFlaw('a 🍊')?.text).toContain('“🍊”');
  expect(headerValueFlaw('café {{tên biến}}')).toBeNull();
});

it('URL thiếu máy chủ, hoặc có khoảng trắng lạ', () => {
  expect(urlFlaw('http://?a=1')?.text).toBe('URL còn thiếu tên máy chủ ở vị trí 8.');
  expect(urlFlaw('https://a.vn/b\u00a0')?.fixed).toBe('https://a.vn/b');
  expect(urlFlaw('https://')).toBeNull();
  expect(urlFlaw('{{host}}/a?b=c:d')).toBeNull();
  expect(urlFlaw('localhost:3000')).toBeNull();
});
