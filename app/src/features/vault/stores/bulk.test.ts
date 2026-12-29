import { describe, expect, it } from 'vitest';
import { vaultItem } from '../../../../tests/vault';
import { linksOf, named, readPicked } from './bulk';

const field = (name: string, linked: string | null = null) => ({
  name,
  place: `kv2:secret:app#${name}`,
  folder: false,
  linked,
});

describe('adding items from a store', () => {
  it("a single-field secret takes the secret's name, several add the field name", () => {
    expect(linksOf('app/prod', [field('password')]).map((one) => one.name)).toEqual(['app/prod']);
    expect(linksOf('app', [field('user'), field('password')]).map((one) => one.name)).toEqual([
      'app.user',
      'app.password',
    ]);
  });

  it('a duplicate name gets a number, already linked places are left alone', () => {
    const links = [
      ...linksOf('khóa', [field('a')]),
      ...linksOf('khóa', [field('b')]),
      ...linksOf('{x}/', [field('c')]),
      ...linksOf('cũ', [field('d', 'Đã có')]),
    ];
    const result = named(links, 'p-', [vaultItem('p-khóa')]);
    expect(result.map((one) => one.name)).toEqual(['p-khóa 2', 'p-khóa 3', 'p-x', 'cũ']);
  });

  it('an overlong name is cut so the vault accepts it', () => {
    const [long] = named(linksOf('🔑'.repeat(300), [field('a')]), 'p-', []);
    expect([...(long?.name ?? '')]).toHaveLength(190);
  });

  const picked = (count: number) =>
    new Map(Array.from({ length: count }, (_, at) => [`cho-${at}`, `tên ${at}`]));

  it('reads several secrets at once in the right order, skipping unreadable ones', async () => {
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

  it('a broken store stops early and says why; the user quitting gives no result', async () => {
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
