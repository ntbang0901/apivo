import { describe, expect, it } from 'vitest';
import { vaultItem } from '../../../../tests/vault';
import { linksOf, named } from './bulk';

const field = (name: string, linked: string | null = null) => ({
  name,
  place: `kv2:secret:app#${name}`,
  folder: false,
  linked,
});

describe('thêm mục từ kho', () => {
  it('secret một trường lấy tên secret, nhiều trường thì thêm tên trường', () => {
    expect(linksOf('app/prod', [field('password')]).map((one) => one.name)).toEqual(['app/prod']);
    expect(linksOf('app', [field('user'), field('password')]).map((one) => one.name)).toEqual([
      'app.user',
      'app.password',
    ]);
  });

  it('tên trùng thì thêm số, chỗ đã liên kết thì để nguyên', () => {
    const links = [
      ...linksOf('khóa', [field('a')]),
      ...linksOf('khóa', [field('b')]),
      ...linksOf('{x}/', [field('c')]),
      ...linksOf('cũ', [field('d', 'Đã có')]),
    ];
    const result = named(links, 'p-', [vaultItem('p-khóa')]);
    expect(result.map((one) => one.name)).toEqual(['p-khóa 2', 'p-khóa 3', 'p-x', 'cũ']);
  });
});
