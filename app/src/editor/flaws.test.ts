import { describe, expect, it } from 'vitest';
import { headerNameFlaw, headerValueFlaw, hiddenFlaw, urlFlaw } from './flaws';

describe('ký tự không thấy được', () => {
  it('nói rõ là gì, ở đâu, và sửa hộ được', () => {
    expect(hiddenFlaw('a\u200bb\u00a0c')).toEqual({
      from: 1,
      to: 2,
      text: 'There is an invisible character U+200B at position 2.',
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
    ['Content Type', "A header name can't contain a space, at position 8.", 'Content-Type'],
    ['Accept:', "A header name can't contain “:”, at position 7.", 'Accept'],
    [
      ' X\u200b-A',
      "A header name can't contain an invisible character U+200B, at position 3.",
      'X-A',
    ],
    ['X-Tên', "A header name can't contain “ê”, at position 4.", null],
    ['X🙂', "A header name can't contain “🙂”, at position 2.", null],
    ['X(y)', "A header name can't contain “(”, at position 2.", null],
  ])('%j', (name, text, fixed) => {
    expect(headerNameFlaw(name)).toMatchObject({ text, fixed });
  });

  it.each(['X-Id_1', ' Accept ', '{{tên header}}', 'X-{{a b}}', ''])('%j dùng được', (name) => {
    expect(headerNameFlaw(name)).toBeNull();
  });
});

it('giá trị header có xuống dòng thì không gửi được', () => {
  const flaw = headerValueFlaw('a\r\n b');
  expect(flaw?.text).toBe("The header value has a line break at position 2, so it can't be sent.");
  expect(flaw?.fixed).toBe('a b');
  expect(headerValueFlaw('Bearer {{token}}')).toBeNull();
});

it('giá trị header có chữ ngoài bảng Latin-1 thì nhắc, không tự sửa', () => {
  expect(headerValueFlaw('Tiếng Việt')).toMatchObject({ from: 2, fixed: null });
  expect(headerValueFlaw('a 🍊')?.text).toContain('“🍊”');
  expect(headerValueFlaw('café {{tên biến}}')).toBeNull();
});

it('URL thiếu máy chủ, hoặc có khoảng trắng lạ', () => {
  expect(urlFlaw('http://?a=1')?.text).toBe('The URL is missing a host at position 8.');
  expect(urlFlaw('https://a.vn/b\u00a0')?.fixed).toBe('https://a.vn/b');
  expect(urlFlaw('https://')).toBeNull();
  expect(urlFlaw('{{host}}/a?b=c:d')).toBeNull();
  expect(urlFlaw('localhost:3000')).toBeNull();
});
