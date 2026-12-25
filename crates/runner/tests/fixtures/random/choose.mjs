/** Bộ chọn có hạt giống: cùng hạt giống thì mọi lựa chọn giống hệt nhau, trên mọi máy. */
export function chooser(seed) {
  let state = 0;
  for (const letter of seed) state = (Math.imul(state ^ letter.codePointAt(0), 0x5bd1e995) + 0x9e3779b9) | 0;

  // mulberry32
  const next = () => {
    state = (state + 0x6d2b79f5) | 0;
    let mixed = Math.imul(state ^ (state >>> 15), 1 | state);
    mixed = (mixed + Math.imul(mixed ^ (mixed >>> 7), 61 | mixed)) ^ mixed;
    return ((mixed ^ (mixed >>> 14)) >>> 0) / 2 ** 32;
  };
  const below = (count) => Math.floor(next() * count);
  const chance = (rate) => next() < rate;
  const pick = (list) => list[below(list.length)];

  return {
    below,
    chance,
    pick,
    /** Từ `least` đến `most` phần tử. */
    list: (least, most, make) => Array.from({ length: least + below(most - least + 1) }, (_, at) => make(at)),
    /** `undefined` khi không trúng, để rải được vào object bằng dấu `...`. */
    maybe: (rate, make) => (chance(rate) ? make() : undefined),
    /** Bảng [[trọng số, giá trị hoặc hàm tạo giá trị], ...]. */
    oneOf(table) {
      let at = next() * table.reduce((sum, [weight]) => sum + weight, 0);
      const [, made] = table.find(([weight]) => (at -= weight) < 0) ?? table[0];
      return typeof made === 'function' ? made() : made;
    },
  };
}
