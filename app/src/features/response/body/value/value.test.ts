import { describe, expect, it } from 'vitest';
import { jsonPath } from '@/features/parts/jsonPath';
import { lastName } from './path';

describe('the path of a value', () => {
  it('written short when possible, escaped when needed', () => {
    expect(jsonPath([])).toBe('$');
    expect(jsonPath(['items', 3, 'giá'])).toBe('$.items[3].giá');
    expect(jsonPath(['tên sách', "O'Reilly\\", '', '1a'])).toBe(
      "$['tên sách']['O\\'Reilly\\\\']['']['1a']",
    );
  });

  it('takes the nearest name for the variable', () => {
    expect(lastName(['data', 'ids', 0])).toBe('ids');
    expect(lastName([0])).toBe('');
  });
});
