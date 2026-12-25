// Biến và chữ. Mỗi biến thuộc một loại, và tên biến cho biết nó thuộc loại nào ở mọi phạm vi. Nhờ vậy một chỗ chỉ
// nhận được loại chữ mà Postman và s1post phải xử lý giống nhau:
//   word  đi được vào mọi chỗ, kể cả URL đã tắt mã hóa và phần đăng nhập
//   line  một dòng ASCII, vì header có chữ ngoài ASCII là chỗ cố ý làm khác
//   text  chữ bất kỳ
//   data  object, chỉ để script đọc ghi, vì ghép object vào request là chỗ cố ý làm khác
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

/** Chữ có thể chứa `{{biến}}` thuộc loại đó hoặc loại hẹp hơn. */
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
 * Giá trị cho một biến thuộc loại `kind`. Mỗi giá trị chỉ nhắc tới một biến khác: nhắc hai lần mà các biến trỏ vòng vào
 * nhau thì chữ dài gấp đôi sau mỗi lượt thay.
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

/** Các biến của một phạm vi: có cái bị tắt, có cái trùng tên. */
export function variables(r, most) {
  return r.list(0, most, () => {
    const { kind, key } = anyName(r);
    return { key, value: value(r, kind), ...r.maybe(0.15, () => ({ disabled: true })) };
  });
}

/** Một dòng dữ liệu. `null` ở đây là chỗ cố ý làm khác. */
export function row(r) {
  const pairs = r.list(0, 4, () => {
    const { kind, key } = anyName(r);
    return [key, value(r, kind) ?? 'thay_null'];
  });
  return Object.fromEntries(pairs);
}
