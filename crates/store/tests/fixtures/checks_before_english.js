// s1post:checks:begin
// Bảng Kiểm tra của s1post viết đoạn này. Sửa tay thì nó thành script thường.
// s1post:checks:rows [{"check":"status","is":"equals","value":"200"}]
;(() => {
pm.test("Mã trạng thái bằng 200", () => equals(statusCode(), "200"));
function fail(message) {
  const error = new Error(message);
  error.name = 'AssertionError';
  throw error;
}
function show(value) {
  if (isExact(value)) return value.slice(3);
  const text = JSON.stringify(value, (key, item) => (isExact(item) ? Number(item.slice(3)) : item));
  return text.length > 200 ? `${text.slice(0, 200)}…` : text;
}

// Số mà JavaScript không giữ đúng được từng chữ số thì `exact` giữ lại thành chuỗi có dấu này.
function isExact(value) {
  return typeof value === 'string' && value.startsWith('\u0001n:');
}
function exact(text) {
  JSON.parse(text);
  const tokens = /"[^"\\]*(?:\\.[^"\\]*)*"|-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?/g;
  return JSON.parse(
    text.replace(tokens, (token) =>
      token[0] === '"' || String(Number(token)) === token ? token : `"\\u0001n:${token}"`,
    ),
  );
}
function kind(value) {
  if (value === null) return 'null';
  if (Array.isArray(value)) return 'array';
  return isExact(value) ? 'number' : typeof value;
}
function decimal(value) {
  const text = isExact(value) ? value.slice(3) : String(value).trim();
  return /^[+-]?(\d+(\.\d*)?|\.\d+)([eE][+-]?\d+)?$/.test(text) ? text : null;
}

// -1, 0 hoặc 1 như khi so hai số; `NaN` khi một bên không phải số.
function order(left, right) {
  const a = decimal(left);
  const b = decimal(right);
  if (a === null || b === null) return NaN;
  if (/[eE]/.test(a + b)) return Math.sign(Number(a) - Number(b));
  const places = Math.max((a.split('.')[1] || '').length, (b.split('.')[1] || '').length);
  const scaled = (text) => {
    const [whole, part = ''] = text.split('.');
    return BigInt(whole + part.padEnd(places, '0'));
  };
  const x = scaled(a);
  const y = scaled(b);
  if (x === y) return 0;
  return x > y ? 1 : -1;
}

// Giá trị mong đợi là chữ người dùng gõ. Viết trong ngoặc kép thì phải đúng là chuỗi đó.
function same(got, want) {
  if (want.length > 1 && want.startsWith('"') && want.endsWith('"')) {
    try {
      return got === JSON.parse(want);
    } catch (error) {
      return got === want;
    }
  }
  const type = kind(got);
  if (type === 'number') return order(got, want) === 0;
  if (type === 'string') return got === want;
  if (type === 'boolean' || type === 'null') return String(got) === want.trim();
  try {
    return like(got, exact(want), false);
  } catch (error) {
    return false;
  }
}

// `partial`: object chỉ cần có đủ những khóa được nêu.
function like(got, want, partial) {
  if (kind(got) !== kind(want)) return false;
  if (kind(got) === 'number') return order(got, want) === 0;
  if (Array.isArray(want)) {
    return got.length === want.length && want.every((item, at) => like(got[at], item, partial));
  }
  if (want !== null && typeof want === 'object') {
    const keys = Object.keys(want);
    if (!partial && Object.keys(got).length !== keys.length) return false;
    return keys.every((key) => Object.prototype.hasOwnProperty.call(got, key) && like(got[key], want[key], partial));
  }
  return got === want;
}

// Một phần tử khớp với điều người dùng gõ: object chỉ cần có đủ các khóa đã viết.
function one(name, value) {
  return { name, many: false, list: value === undefined ? [] : [value] };
}
function statusCode() {
  return one('mã trạng thái', pm.response.code);
}
function present(found) {
  if (!found.list.length) fail(`không có ${found.name}`);
}
function everyValue(found, ok) {
  present(found);
  const at = found.list.findIndex((value) => !ok(value));
  if (at >= 0) fail(`nhận được ${show(found.list[at])}${found.many ? ` ở kết quả thứ ${at + 1}` : ''}`);
}
function equals(found, want) {
  everyValue(found, (value) => same(value, want));
}
})();
// s1post:checks:end
