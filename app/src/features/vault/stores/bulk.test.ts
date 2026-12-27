import { describe, expect, it } from 'vitest';
import { vaultItem } from '../../../../tests/vault';
import { linksOf, named, readPicked } from './bulk';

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

  it('tên quá dài thì cắt bớt để két nhận được', () => {
    const [long] = named(linksOf('🔑'.repeat(300), [field('a')]), 'p-', []);
    expect([...(long?.name ?? '')]).toHaveLength(190);
  });

  const picked = (count: number) =>
    new Map(Array.from({ length: count }, (_, at) => [`cho-${at}`, `tên ${at}`]));

  it('đọc nhiều secret cùng lúc mà vẫn đúng thứ tự, và bỏ qua cái không đọc được', async () => {
    let running = 0;
    let most = 0;
    const seen: number[] = [];
    const reading = await readPicked(
      picked(40),
      async (place) => {
        most = Math.max(most, ++running);
        await new Promise((done) => setTimeout(done, place.endsWith('1') ? 8 : 1));
        running--;
        if (place === 'cho-7') throw new Error('không có quyền');
        return [field(place)];
      },
      (done) => seen.push(done),
    );
    const names = [...picked(40).values()].filter((name) => name !== 'tên 7');
    expect(reading?.links.map(({ name }) => name)).toEqual(names);
    expect(reading?.failed).toEqual([{ name: 'tên 7', reason: 'Không có quyền' }]);
    expect(most).toBe(8);
    expect(seen.at(-1)).toBe(40);
  });

  it('kho hỏng thì dừng sớm và nói lý do, người dùng thôi thì không có kết quả', async () => {
    let asked = 0;
    const broken = async () => {
      asked++;
      throw new Error('kho không trả lời');
    };
    await expect(readPicked(picked(300), broken, () => {})).rejects.toThrow('kho không trả lời');
    expect(asked).toBeLessThan(20);
    expect(
      await readPicked(
        picked(3),
        async () => undefined,
        () => {},
      ),
    ).toBeUndefined();
  });
});
