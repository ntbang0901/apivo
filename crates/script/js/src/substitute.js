// Thay {{biến}} trong chuỗi, object và mảng.
const PATTERN = /\{\{([^{}]*?)\}\}/g;
// Biến trỏ vòng tròn vào nhau thì dừng ở đây thay vì chạy mãi. Phải bằng số lượt phía Rust dùng cho request.
const MAX_PASSES = 19;

let dynamic = () => undefined;
// Phần đọc và tính biểu thức dùng chung với lúc gửi request, nằm ở phía Rust.
let expressions = { names: () => undefined, value: () => undefined };

// Object ra JSON, vì "[object Object]" không dùng được vào việc gì.
function text(value) {
  if (typeof value === 'function') return text(value());
  const shown = String(value);
  return typeof value === 'object' && shown.includes('[object Object]') ? JSON.stringify(value) : shown;
}

function look(name, find) {
  const own = find(name);
  return own === undefined && name[0] === '$' ? dynamic(name) : own;
}

// `{{tên | hàm}}`. `undefined` khi không phải biểu thức hoặc chưa tính được, để chỗ đó giữ nguyên.
function computed(expression, find, depth) {
  // Biến chứa biểu thức đọc lại chính nó thì dừng ở đây thay vì tràn ngăn xếp.
  if (depth >= MAX_PASSES || !expression.includes('|')) return undefined;
  const names = expressions.names(expression);
  if (!names) return undefined;
  const values = names.map((name) => {
    const value = look(name, find);
    return value === undefined ? undefined : replaceText(text(value), find, depth + 1);
  });
  return expressions.value(expression, values) ?? undefined;
}

function replaceText(input, find, depth = 0) {
  if (typeof input !== 'string') return input;
  let current = input;
  for (let pass = 0; pass < MAX_PASSES && current.includes('{{'); pass += 1) {
    let changed = false;
    current = current.replace(PATTERN, (whole, name) => {
      let value = look(name, find);
      // `null` là một giá trị, chỉ `undefined` mới là chưa có.
      if (value === undefined) value = computed(name, find, depth);
      if (value === undefined) return whole;
      changed = true;
      return text(value);
    });
    if (!changed) break;
  }
  return current;
}

// Như Postman: object ngoài cùng được chép ra, mọi thứ nằm bên trong bị sửa tại chỗ.
function replaceDeep(value, find) {
  if (typeof value === 'string') return replaceText(value, find);
  if (value === null || typeof value !== 'object') return value;
  const out = Array.isArray(value) ? value : shallowCopy(value);
  replaceInside(out, find, new Set([value]));
  return out;
}

// Object của SDK phải giữ lớp của nó, để script gọi tiếp được `getPath()` hay `toString()` trên kết quả.
function shallowCopy(value) {
  if (!(value instanceof require('#sdk/property').PropertyBase)) return { ...value };
  const out = Object.create(Object.getPrototypeOf(value), Object.getOwnPropertyDescriptors(value));
  out.setParent(value.parent());
  return out;
}

function replaceInside(target, find, seen) {
  if (ArrayBuffer.isView(target)) return;
  for (const key of Object.keys(target)) {
    const item = target[key];
    if (typeof item === 'string') Reflect.set(target, key, replaceText(item, find));
    else if (item !== null && typeof item === 'object' && !seen.has(item)) {
      seen.add(item);
      replaceInside(item, find, seen);
    }
  }
}

module.exports = {
  replaceText,
  replaceDeep,
  setDynamic(lookup) {
    dynamic = lookup;
  },
  setExpressions(native) {
    expressions = native;
  },
};
