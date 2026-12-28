// Variables and text. Each variable has a kind, and its name tells the kind in every scope. So a place only receives
// text that the reference and s1post must handle alike:
//   word  fits anywhere, including unencoded URLs and userinfo
//   line  one line of ASCII, since s1post deliberately differs on non-ASCII headers
//   text  any text
//   data  objects, only for scripts to read and write, since s1post deliberately differs when putting one into a request
export const NAMES = { word: ['w1', 'w2', 'w-3'], line: ['l1', 'l 2'], text: ['t1', 'chữ', 't.3'], data: ['o1', 'o2'] };

const PIECES = {
  word: ['a', 'B2', 'x-y_z.~', '0', '007', '1.50', 'true', 'null', 'undefined'],
  line: [
    'a b', ' ', ',', ';', ':', '=', '&', '?', '/', '#', '%', '%20', '%zz', '+', '"', "'", '\\', '<b>', '{', '}', '}}', '{{',
    '{{ w1 }}', '[1]', '|', '^', '`', '~!@$*()_', '{"k":[1,2]}',
  ],
  text: ['đ', 'Tiếng Việt', 'e\u0301', '😀', '\n', '\r\n', '\t', '\u00a0', '\u200b', '漢字', 'ß'],
};
const WITHIN = { word: ['word'], line: ['word', 'line'], text: ['word', 'line', 'text'] };
const SCALARS = [0, 1, -3, 1.5, 1e21, 0.0000015, true, false];
const OBJECTS = [{}, { a: 1 }, { a: { b: [1, 'x', { c: null }] }, d: '' }, [{ a: 1 }, 2], [], [[1], [2, [3]]], { 'có dấu': 'ổ', '': 0 }, 'chữ', 7, null];

const name = (r, kind) => r.pick(NAMES[r.pick(WITHIN[kind])]);

/** Text that may hold `{{variables}}` of this kind or a narrower one. */
export function template(r, kind) {
  const parts = r.list(1, 3, () => r.oneOf([
    [3, () => r.pick(PIECES[r.pick(WITHIN[kind])])],
    [3, () => `{{${name(r, kind)}}}`],
    [0.3, '{{khong_co}}'],
  ]));
  return parts.join('');
}

export function plain(r, kind) {
  return r.list(1, 2, () => r.pick(PIECES[r.pick(WITHIN[kind])])).join('');
}

/**
 * A value for a variable of kind `kind`. A value refers to at most one other variable: with two, variables that refer
 * to each other double the text on each substitution.
 */
export function value(r, kind) {
  if (kind === 'data') return r.pick(OBJECTS);
  return r.oneOf([
    [4, () => plain(r, kind)],
    [2, () => plain(r, kind) + `{{${name(r, kind)}}}`],
    [2, () => r.pick(SCALARS)],
    [1, () => r.list(0, 3, () => r.oneOf([[1, () => r.pick(SCALARS)], [1, () => r.pick(PIECES.word)]]))],
    [0.5, ''],
    [0.5, null],
  ]);
}

export const anyName = (r) => {
  const kind = r.pick(Object.keys(NAMES));
  return { kind, key: r.pick(NAMES[kind]) };
};

/** The variables of one scope: some disabled, some sharing a name. */
export function variables(r, most) {
  return r.list(0, most, () => {
    const { kind, key } = anyName(r);
    return { key, value: value(r, kind), ...r.maybe(0.15, () => ({ disabled: true })) };
  });
}

/** One data row. s1post deliberately differs on `null` here. */
export function row(r) {
  const pairs = r.list(0, 4, () => {
    const { kind, key } = anyName(r);
    return [key, value(r, kind) ?? 'thay_null'];
  });
  return Object.fromEntries(pairs);
}
