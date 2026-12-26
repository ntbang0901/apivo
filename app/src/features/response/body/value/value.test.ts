import { describe, expect, it } from 'vitest';
import { jsonPath } from '@/features/parts/jsonPath';
import { append, checkFor } from './check';
import { accessor, lastName, soundsSecret } from './path';

describe('đường dẫn của giá trị', () => {
  it('viết gọn khi được, thoát ký tự khi cần', () => {
    expect(jsonPath([])).toBe('$');
    expect(jsonPath(['items', 3, 'giá'])).toBe('$.items[3].giá');
    expect(jsonPath(['tên sách', "O'Reilly\\", '', '1a'])).toBe(
      "$['tên sách']['O\\'Reilly\\\\']['']['1a']",
    );
    expect(accessor(['a', 0])).toBe('pm.response.json().a[0]');
  });

  it('lấy tên gần nhất để đặt cho biến', () => {
    expect(lastName(['data', 'ids', 0])).toBe('ids');
    expect(lastName([0])).toBe('');
  });
});

describe('thêm bước kiểm tra', () => {
  it('so đúng giá trị đang thấy', () => {
    expect(checkFor(['items', 0, 'giá'], '12.50').code).toBe(
      'pm.test("$.items[0].giá", () => {\n  pm.expect(pm.response.json().items[0].giá).to.eql(12.50);\n});\n',
    );
    expect(checkFor(['a'], '{\n  "b": 1\n}').code).toContain('.to.eql({\n    "b": 1\n  });');
  });

  it('không ghi giá trị trông như bí mật vào script', () => {
    const { code, onlyKind } = checkFor(['access_token'], '"rất bí mật"');
    expect(onlyKind).toBe(true);
    expect(code).not.toContain('rất bí mật');
    expect(code).toContain(".to.be.a('string')");
    const inside = checkFor(['data'], '{"user": {"password" : "rất bí mật"}}');
    expect(inside.onlyKind).toBe(true);
    expect(inside.code).not.toContain('rất bí mật');
    expect(checkFor(['credentials', 'value'], '"rất bí mật"').code).not.toContain('rất bí mật');
    expect(checkFor(['data'], '{"title": "token"}').onlyKind).toBe(false);
    expect(checkFor(['list'], `[${'1,'.repeat(2000)}1]`).code).toContain(".to.be.an('array')");
  });

  it('không dính vào đoạn đã có', () => {
    expect(append('', 'b')).toBe('b');
    expect(append('a;\n\n\n', 'b')).toBe('a;\n\nb');
  });

  it('nhận ra tên của thứ bí mật', () => {
    expect(['access_token', 'apiKey', 'matKhau', 'password'].every(soundsSecret)).toBe(true);
    expect(['title', 'price', 'id'].some(soundsSecret)).toBe(false);
  });
});
