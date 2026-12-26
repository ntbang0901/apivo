import { describe, expect, it } from 'vitest';
import { jsonPath } from '@/features/parts/jsonPath';
import { lastName } from './path';

describe('đường dẫn của giá trị', () => {
  it('viết gọn khi được, thoát ký tự khi cần', () => {
    expect(jsonPath([])).toBe('$');
    expect(jsonPath(['items', 3, 'giá'])).toBe('$.items[3].giá');
    expect(jsonPath(['tên sách', "O'Reilly\\", '', '1a'])).toBe(
      "$['tên sách']['O\\'Reilly\\\\']['']['1a']",
    );
  });

  it('lấy tên gần nhất để đặt cho biến', () => {
    expect(lastName(['data', 'ids', 0])).toBe('ids');
    expect(lastName([0])).toBe('');
  });
});
