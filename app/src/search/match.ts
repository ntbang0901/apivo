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

/** Chữ đã bỏ dấu sẵn, để danh sách dài không phải làm lại việc đó sau mỗi phím gõ. */
export interface Prepared {
  name: string;
  /** Chữ đầu của từng từ trong tên. */
  initials: string;
  rest: string;
}

export function prepare(title: string, detail = ''): Prepared {
  const name = fold(title);
  const initials = (name.match(/[a-z0-9]+/g) ?? []).map((word) => word.charAt(0)).join('');
  return { name, initials, rest: fold(detail) };
}

export const wordsOf = (query: string): string[] => fold(query).split(/\s+/).filter(Boolean);

/** Dưới mức này cho mỗi từ là chỉ khớp rải rác, thường không phải thứ người dùng muốn. */
export const CLEAR = 2;

/**
 * Điểm càng cao càng sát, `0` là không khớp. Mọi từ đang tìm đều phải có mặt trong tên hoặc
 * trong phần chi tiết.
 */
export function score(query: string, title: string, detail = ''): number {
  return rate(wordsOf(query), prepare(title, detail));
}

export function rate(words: string[], text: Prepared): number {
  let total = 0;
  for (const word of words) {
    const points = rateWord(word, text);
    if (points === 0) return 0;
    total += points;
  }
  // Cùng khớp thì tên ngắn hơn đứng trước.
  return total + 1 / (1 + text.name.length);
}

function rateWord(word: string, { name, initials, rest }: Prepared): number {
  if (name.startsWith(word)) return 8;
  const at = placeOf(word, name);
  if (at === 'start') return 6;
  if (word.length > 1 && initials.includes(word)) return 5;
  if (at === 'middle') return 4;
  if (rest.includes(word)) return CLEAR;
  return isSpread(word, name) ? 1 : 0;
}

/** `word` nằm ở đầu một từ của `text`, hay chỉ nằm giữa từ. */
function placeOf(word: string, text: string): 'start' | 'middle' | null {
  let at = text.indexOf(word);
  if (at < 0) return null;
  for (; at >= 0; at = text.indexOf(word, at + 1)) {
    if (!/[a-z0-9]/.test(text.charAt(at - 1))) return 'start';
  }
  return 'middle';
}

/** Thưa hơn thế này thì câu dài nào cũng khớp. */
const LOOSEST = 3;

/** Các chữ của `word` xuất hiện đúng thứ tự và không quá thưa, tính từ đầu một từ của `text`. */
function isSpread(word: string, text: string): boolean {
  for (
    let start = text.indexOf(word[0] ?? '');
    start >= 0;
    start = text.indexOf(word[0] ?? '', start + 1)
  ) {
    if (/[a-z0-9]/.test(text.charAt(start - 1))) continue;
    let at = start;
    for (const letter of word.slice(1)) at = at < 0 ? at : text.indexOf(letter, at + 1);
    if (at < 0) return false;
    if (at - start < word.length * LOOSEST) return true;
  }
  return false;
}
