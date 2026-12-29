/** Lowercase without accents, so typing "dang nhap" still finds "Đăng nhập". */
export function fold(text: string): string {
  return text
    .normalize('NFD')
    .replace(/\p{M}+/gu, '')
    .replace(/[đĐ]/g, 'd')
    .toLowerCase();
}

/** Where `wanted` is in `text`, despite case or accents. */
export function spanOf(wanted: string, text: string): [from: number, to: number] | null {
  const word = fold(wanted);
  let folded = '';
  /** Which character of `text` produced this character of `folded`. */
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

/** Every searched word is in this text, ignoring accents and case. */
export function includesWords(query: string, text: string): boolean {
  const all = fold(text);
  return fold(query)
    .split(/\s+/)
    .every((word) => all.includes(word));
}

/** Text already stripped of accents, so long lists need not redo it after every key. */
export interface Prepared {
  name: string;
  /** The first letter of each word in the name. */
  initials: string;
  rest: string;
}

export function prepare(title: string, detail = ''): Prepared {
  const name = fold(title);
  const initials = (name.match(/[a-z0-9]+/g) ?? []).map((word) => word.charAt(0)).join('');
  return { name, initials, rest: fold(detail) };
}

export const wordsOf = (query: string): string[] => fold(query).split(/\s+/).filter(Boolean);

/** Below this per word it is only a scattered match, usually not what the user wants. */
export const CLEAR = 2;

/** A higher score is closer, `0` is no match. Every searched word must be in the name or the details. */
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
  // On equal matches the shorter name comes first.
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

/** Whether `word` is at the start of a word of `text`, or only mid-word. */
function placeOf(word: string, text: string): 'start' | 'middle' | null {
  let at = text.indexOf(word);
  if (at < 0) return null;
  for (; at >= 0; at = text.indexOf(word, at + 1)) {
    if (!/[a-z0-9]/.test(text.charAt(at - 1))) return 'start';
  }
  return 'middle';
}

/** Sparser than this, any long sentence would match. */
const LOOSEST = 3;

/** The letters of `word` appear in order and not too sparsely, starting at a word start of `text`. */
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
