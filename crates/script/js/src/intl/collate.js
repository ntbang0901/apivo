const { findLocale } = require('#intl/locales');
const { checkOptions, ANY } = require('#intl/numbers');

// So sánh chuỗi theo thứ tự từ điển như Postman: chữ cái trước, rồi dấu, rồi hoa thường. Bản có sẵn của QuickJS
// chỉ so mã ký tự, nên "Z" đứng trước "a" và mọi chữ có dấu đứng sau "z".
const ORDER = '_-,;:!?.\'"()[]{}@*/\\&#%`^+<=>|~$0123456789abcdefghijklmnopqrstuvwxyz';
const RANKS = new Map([...ORDER].map((letter, at) => [letter, at + 1]));
// Thứ tự giữa các dấu trên cùng một chữ: a, á, à, ă, â, ã, ả, ạ.
const MARKS = '\u0335\u0338\u0301\u0300\u0306\u0302\u030c\u030a\u0308\u030b\u0303\u0307\u0309\u031b\u0323';
// Tiếng Việt coi đ, ă, â, ê, ô, ơ, ư là chữ cái riêng, còn thanh thì theo thứ tự huyền, hỏi, ngã, sắc, nặng.
const LETTER_MARKS = '\u0335\u0306\u0302\u031b';
const TONES = '\u0300\u0309\u0303\u0301\u0323';
// NFD không tách được dấu của các chữ này, nhưng chúng vẫn là một biến thể của chữ gốc.
const STROKED = { đ: 'd\u0335', Đ: 'D\u0335', ł: 'l\u0335', Ł: 'L\u0335', ø: 'o\u0338', Ø: 'O\u0338' };

const OPTIONS = {
  sensitivity: [['base', 'accent', 'case', 'variant'], []],
  caseFirst: [['false', false, 'upper', 'lower'], []],
  usage: [['sort'], ['search']],
  ignorePunctuation: [[false], [true]],
  collation: [['default'], ANY],
};

function split(text, isVietnamese) {
  const plain = /^[\x20-\x7e]*$/.test(text) ? text : text.normalize('NFD').replace(/[đĐłŁøØ]/g, (letter) => STROKED[letter]);
  const letters = [];
  const kinds = [];
  const marks = [];
  for (const letter of plain) {
    if (letter < '\u0300' || letter > '\u036f') {
      letters.push(letter);
      continue;
    }
    const at = Math.max(0, letters.length - 1);
    const kind = isVietnamese ? LETTER_MARKS.indexOf(letter) : -1;
    if (kind >= 0) kinds[at] = kind + 1;
    else marks[at] = (marks[at] ?? '') + String.fromCharCode((isVietnamese ? TONES : MARKS).indexOf(letter) + 2);
  }
  return { letters, kinds, marks };
}

const rank = (letter) => (letter === ' ' ? 0 : (RANKS.get(letter.toLowerCase()) ?? 1000 + letter.toLowerCase().codePointAt(0)));
const isDigit = (letter) => letter >= '0' && letter <= '9';

function compareLetters(left, right, isNumeric) {
  let a = 0;
  let b = 0;
  while (a < left.letters.length && b < right.letters.length) {
    if (isNumeric && isDigit(left.letters[a]) && isDigit(right.letters[b])) {
      const [first, second] = [numberAt(left.letters, a), numberAt(right.letters, b)];
      if (first.value !== second.value) return first.value < second.value ? -1 : 1;
      a = first.end;
      b = second.end;
      continue;
    }
    const gap = rank(left.letters[a]) - rank(right.letters[b]) || (left.kinds[a] ?? 0) - (right.kinds[b] ?? 0);
    if (gap) return Math.sign(gap);
    a += 1;
    b += 1;
  }
  return Math.sign(left.letters.length - a - (right.letters.length - b));
}

function numberAt(letters, from) {
  let end = from;
  while (end < letters.length && isDigit(letters[end])) end += 1;
  return { value: BigInt(letters.slice(from, end).join('')), end };
}

function compareEach(left, right, pick) {
  for (let at = 0; at < Math.max(left.letters.length, right.letters.length); at += 1) {
    const [a, b] = [pick(left, at), pick(right, at)];
    if (a !== b) return a < b ? -1 : 1;
  }
  return 0;
}

function compare(left, right, { sensitivity = 'variant', numeric = false, caseFirst, isVietnamese = false } = {}) {
  if (left === right) return 0;
  const [a, b] = [split(left, isVietnamese), split(right, isVietnamese)];
  const isAccentRead = sensitivity === 'variant' || sensitivity === 'accent';
  const isCaseRead = sensitivity === 'variant' || sensitivity === 'case';
  const upper = caseFirst === 'upper' ? -1 : 1;
  return (
    compareLetters(a, b, numeric) ||
    (isAccentRead && compareEach(a, b, ({ marks }, at) => marks[at] ?? '')) ||
    (isCaseRead && compareEach(a, b, ({ letters }, at) => (letters[at] !== letters[at]?.toLowerCase() ? upper : 0))) ||
    0
  );
}

function createCollator(locales, options = {}, gap) {
  const { name } = findLocale(locales, gap);
  checkOptions(options, OPTIONS, 'Collator', gap);
  const { sensitivity = 'variant', numeric = false, caseFirst = 'false', usage = 'sort' } = options;
  const plan = { sensitivity, numeric: Boolean(numeric), caseFirst: String(caseFirst), isVietnamese: name.startsWith('vi') };
  return {
    compare: (left, right) => compare(String(left), String(right), plan),
    // Thứ tự chữ chỉ theo ngôn ngữ, nên V8 bỏ phần vùng của tiếng Việt.
    resolved: () => ({ locale: plan.isVietnamese ? 'vi' : name, usage, sensitivity, ignorePunctuation: false, collation: 'default', numeric: plan.numeric, caseFirst: plan.caseFirst }),
  };
}

module.exports = { createCollator };
