/** Chữ thường và bỏ dấu, để gõ "dang nhap" vẫn ra "Đăng nhập". */
export function fold(text: string): string {
  return text
    .normalize('NFD')
    .replace(/\p{M}+/gu, '')
    .replace(/[đĐ]/g, 'd')
    .toLowerCase();
}

/** Chỗ `wanted` nằm trong `text`, dù khác hoa thường hay dấu. */
export function spanOf(wanted: string, text: string): [from: number, to: number] | null {
  const word = fold(wanted);
  let folded = '';
  /** Chữ thứ mấy của `text` cho ra chữ này của `folded`. */
  const places: number[] = [];
  let at = 0;
  for (const letter of text) {
    const plain = fold(letter);
    folded += plain;
    for (let count = plain.length; count > 0; count--) places.push(at);
    at += letter.length;
  }
  const found = word ? folded.indexOf(word) : -1;
  if (found < 0) return null;
  return [places[found] ?? 0, places[found + word.length] ?? text.length];
}

/** Mọi từ đang tìm đều có trong chữ này, không kể dấu và hoa thường. */
export function includesWords(query: string, text: string): boolean {
  const all = fold(text);
  return fold(query)
    .split(/\s+/)
    .every((word) => all.includes(word));
}

/**
 * Điểm càng cao càng sát, `0` là không khớp. Mọi từ đang tìm đều phải có mặt trong tên hoặc
 * trong phần chi tiết.
 */
export function score(query: string, title: string, detail = ''): number {
  const name = fold(title);
  const rest = fold(detail);
  let total = 0;
  for (const word of fold(query).split(/\s+/).filter(Boolean)) {
    const points = scoreWord(word, name, rest);
    if (points === 0) return 0;
    total += points;
  }
  // Cùng khớp thì tên ngắn hơn đứng trước.
  return total + 1 / (1 + name.length);
}

function scoreWord(word: string, name: string, rest: string): number {
  if (name.startsWith(word)) return 8;
  if (new RegExp(`[^a-z0-9]${literal(word)}`).test(name)) return 6;
  if (name.includes(word)) return 4;
  if (rest.includes(word)) return 2;
  return isSpread(word, name) ? 1 : 0;
}

const literal = (text: string) => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

/** Các chữ của `word` xuất hiện đúng thứ tự trong `text`, dù cách nhau. */
function isSpread(word: string, text: string): boolean {
  let from = 0;
  for (const letter of word) {
    const at = text.indexOf(letter, from);
    if (at < 0) return false;
    from = at + 1;
  }
  return true;
}
