import { describe, expect, it } from 'vitest';
import { checkOfValue, headerCheck } from './checks';

const row = (path: (string | number)[], raw: string) => checkOfValue(path, raw).row;

describe('kiểm tra từ một giá trị', () => {
  it('so đúng giá trị đang thấy', () => {
    expect(row(['items', 0, 'giá'], '12.50')).toMatchObject({
      check: 'json',
      path: '$.items[0].giá',
      is: 'equals',
      value: '12.50',
    });
    expect(row(['a'], '"Dế Mèn"').value).toBe('Dế Mèn');
    expect(row(['a'], '9007199254740993').value).toBe('9007199254740993');
    expect(row(['a'], '{\n  "b c": 1,\n  "d": "x y"\n}').value).toBe('{"b c":1,"d":"x y"}');
  });

  it('viết chuỗi trông như số trong ngoặc kép, để đổi kiểu thì hỏng', () => {
    expect(row(['id'], '"5"').value).toBe('"5"');
    expect(row(['ok'], '"true"').value).toBe('"true"');
  });

  it('không ghi vào bảng thứ trông như bí mật, quá dài hay sẽ bị hiểu là biến', () => {
    const token = checkOfValue(['access_token'], '"rất bí mật"');
    expect(token.onlyKind).toBe(true);
    expect(token.row).toMatchObject({ is: 'type', value: 'string' });
    const inside = checkOfValue(['data'], '{"user": {"password" : "rất bí mật"}}');
    expect(inside.row.value).toBe('object');
    expect(row(['credentials', 'value'], '"rất bí mật"').value).toBe('string');
    expect(checkOfValue(['data'], '{"title": "token"}').onlyKind).toBe(false);
    expect(row(['list'], `[${'1,'.repeat(2000)}1]`).value).toBe('array');
    expect(row(['mẫu'], '"{{id}}"').value).toBe('string');
  });
});

describe('kiểm tra từ một header', () => {
  const pair = (name: string, value: string, secret = false) => ({ name, value, secret });

  it('giữ ngoặc kép của ETag, vì ngoặc ngoài cùng nghĩa là đúng chuỗi này', () => {
    const etag = pair('ETag', '"b7f1"');
    expect(headerCheck(etag, [etag])).toMatchObject({ is: 'equals', value: '"\\"b7f1\\""' });
    const type = pair('Content-Type', 'text/html');
    expect(headerCheck(type, [type, etag])).toMatchObject({ is: 'equals', value: 'text/html' });
  });

  it('header lặp lại thì chỉ đòi có giá trị đó', () => {
    const received = [pair('Vary', 'Origin'), pair('vary', 'Accept')];
    expect(headerCheck(received[0] as never, received)).toMatchObject({
      is: 'contains',
      value: 'Origin',
    });
  });

  it('không chép giá trị bí mật vào bảng', () => {
    const cookie = pair('Set-Cookie', 'phien=1', true);
    const login = pair('X-Login', 'Bearer rat-kin-123');
    expect(headerCheck(cookie, [cookie])).toBeNull();
    expect(headerCheck(login, [login])).toBeNull();
  });
});
