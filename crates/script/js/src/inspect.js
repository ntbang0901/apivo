// Đổi giá trị bất kỳ thành JSON để in ra console. File này cũng được chạy trong Node khi sinh fixture, nên
// nhận diện kiểu bằng thẻ [[Class]] chứ không bằng instanceof: giá trị ở đó đến từ một context khác.
const MAX_DEPTH = 60;
const MAX_BYTES = 10_000;
// Một lần in dài hơn mức này thì không ai đọc nổi, còn đi hết một object lớn thì tốn hết bộ nhớ của script.
const MAX_VALUES = 50_000;
const MAX_TEXT = 5_000_000;
const CUT = '… (chưa in hết)';

// Phần còn được in của lần gọi `encode` hiện tại.
let left = { values: 0, text: 0 };

const tagOf = (value) => Object.prototype.toString.call(value).slice(8, -1);

// `limits` để cho lần gọi cần đủ dữ liệu, không phải chỉ để xem.
function encode(value, limits = { values: MAX_VALUES, text: MAX_TEXT }) {
  const outer = left;
  left = { ...limits };
  try {
    return walk(value, []);
  } finally {
    // Getter của người dùng có thể gọi `console.log` ngay trong lúc đang in.
    left = outer;
  }
}

function text(value) {
  const shown = value.length > left.text ? value.slice(0, left.text) + CUT : value;
  left.text = Math.max(0, left.text - value.length);
  return shown;
}

// Như `Array.from(items, change)`, nhưng dừng khi đã in đủ nhiều.
function take(items, change) {
  const out = [];
  for (const item of items) {
    if (left.values <= 0) {
      out.push(CUT);
      break;
    }
    out.push(change(item));
  }
  return out;
}

function walk(value, path) {
  left.values -= 1;
  switch (typeof value) {
    case 'string':
      return text(value);
    case 'boolean':
      return value;
    case 'undefined':
      return 'undefined';
    case 'number':
      return Number.isFinite(value) ? value : String(value);
    case 'bigint':
      return `${value}n`;
    case 'symbol':
      return value.toString();
    case 'function':
      return value.name ? `[Function: ${value.name}]` : '[Function]';
    default:
  }
  if (value === null) return null;
  if (path.includes(value)) return '[Circular]';
  if (path.length >= MAX_DEPTH) return Array.isArray(value) ? '[Array]' : '[Object]';
  const inner = [...path, value];
  try {
    return object(value, inner);
  } catch (error) {
    // Getter hay Proxy của người dùng có thể ném lỗi; in console không được làm hỏng script.
    return `[không đọc được: ${reason(error)}]`;
  }
}

function reason(error) {
  try {
    return String(error?.message ?? error);
  } catch {
    return 'lỗi không rõ';
  }
}

function object(value, path) {
  const tag = tagOf(value);
  if (tag === 'Error' || value instanceof Error) return failure(value, path);
  if (typeof value.toJSON === 'function' && tag !== 'Date') return walk(value.toJSON(), path);
  if (Array.isArray(value)) return take(value, (item) => walk(item, path));
  if (ArrayBuffer.isView(value) && tag !== 'DataView') {
    const data = Array.from(value.subarray(0, MAX_BYTES), (item) => walk(item, path));
    return value.length > MAX_BYTES ? { type: tag, length: value.length, data } : { type: tag, data };
  }
  switch (tag) {
    case 'Date':
      return Number.isNaN(value.getTime()) ? 'Invalid Date' : value.toISOString();
    case 'RegExp':
      return String(value);
    case 'Boolean':
    case 'Number':
    case 'String':
      return walk(value.valueOf(), path);
    case 'Map':
      return { type: 'Map', entries: take(value, ([key, item]) => [walk(key, path), walk(item, path)]) };
    case 'Set':
      return { type: 'Set', values: take(value, (item) => walk(item, path)) };
    case 'ArrayBuffer':
      return `[ArrayBuffer { byteLength: ${value.byteLength} }]`;
    case 'Promise':
    case 'WeakMap':
    case 'WeakSet':
    case 'WeakRef':
      return `[${tag}]`;
    default:
      return fields(value, path);
  }
}

function fields(value, path) {
  const out = {};
  for (const key of Object.keys(value)) {
    if (left.values <= 0) {
      out['…'] = CUT;
      break;
    }
    const shown = walk(value[key], path);
    // Gán thẳng `out.__proto__` thì đổi prototype chứ không tạo khóa.
    if (key === '__proto__') Object.defineProperty(out, key, { value: shown, enumerable: true, configurable: true, writable: true });
    else out[key] = shown;
  }
  return out;
}

function failure(error, path) {
  const { stack, ...own } = fields(error, path);
  return { type: 'Error', name: String(error.name), message: String(error.message), ...own };
}

module.exports = { encode };
