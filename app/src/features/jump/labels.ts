/**
 * Chữ nằm quanh hàng phím giữa, bỏ những chữ mà bộ gõ Telex dùng để đánh dấu hay ghép nguyên âm
 * (a, d, e, o, w, s, f, r, x, j, z), để không có nhãn nào bị gõ thành chữ khác.
 */
const LETTERS = [...'HKLNGTBVCPIYM'];

/**
 * `count` nhãn, không nhãn nào là phần đầu của nhãn khác nên gõ đủ là đi ngay. Nhãn ngắn nằm trước.
 */
export function makeLabels(count: number): string[] {
  let labels = [''];
  while (labels.length < count) {
    // Kéo dài một nhãn thì mất một và thêm được cả bộ chữ, nên chỉ kéo dài vừa đủ, từ cuối lên.
    const [short = '', ...rest] = labels.toReversed().sort((a, b) => a.length - b.length);
    labels = [...rest, ...LETTERS.map((letter) => short + letter)];
  }
  return labels.toSorted((a, b) => a.length - b.length || order(a) - order(b)).slice(0, count);
}

const order = (label: string) =>
  [...label].reduce((sum, letter) => sum * LETTERS.length + LETTERS.indexOf(letter), 0);

/** Phím vật lý của một chữ cái, nên bộ gõ và bàn phím nước nào cũng gõ được nhãn. */
export const letterOf = ({ code }: Pick<KeyboardEvent, 'code'>): string | null =>
  /^Key([A-Z])$/.exec(code)?.[1] ?? null;
