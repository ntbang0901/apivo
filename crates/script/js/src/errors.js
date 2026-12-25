// Đổi mọi thứ script ném ra thành { name, message, stack }: stack chỉ còn khung của người dùng, và câu lỗi
// của QuickJS được viết lại theo câu quen thuộc của V8.
let file = '';
let lines = [];
// Độ dài mã bọc đứng trước dòng đầu của người dùng.
let columnsBefore = 0;
let isMemoryFull = () => false;

// Dựng sẵn, vì lúc hết bộ nhớ thì cả những hàm có sẵn mà `describe` dùng cũng có thể hỏng.
const OUT_OF_MEMORY = { name: 'InternalError', message: 'script dùng quá giới hạn bộ nhớ', stack: 'InternalError: script dùng quá giới hạn bộ nhớ' };

function setup(options) {
  ({ file, columnsBefore, isMemoryFull } = options);
  lines = options.source.split('\n');
}

// Lỗi của chính phần khung. Khai báo từng thuộc tính vì script có thể đã khóa `Error.prototype`.
function make(name, message, stack = '') {
  const error = new Error(message);
  for (const [key, value] of [['name', name], ['stack', stack]]) {
    Object.defineProperty(error, key, { value, writable: true, configurable: true });
  }
  return error;
}

function describe(error) {
  // QuickJS ném ra null khi không còn chỗ tạo object lỗi.
  if (error === null && isMemoryFull()) return OUT_OF_MEMORY;
  try {
    return explain(error);
  } catch {
    // Đọc object do script ném ra có thể chạy mã của script, và mã đó cũng ném lỗi được.
    const message = 'script ném ra một giá trị không đọc được';
    return { name: 'Error', message, stack: `Error: ${message}` };
  }
}

function explain(error) {
  const isObject = error !== null && typeof error === 'object';
  const frames = isObject ? userFrames(error.stack) : [];
  const name = isObject && typeof error.name === 'string' && error.name ? error.name : 'Error';
  const original = messageOf(error, isObject);
  const message = isObject && !isUserMade(error, frames[0]) ? rewrite(name, original, frames[0]) : original;
  const stack = [`${name}: ${message}`, ...frames.map(show)].join('\n');
  return { name, message, stack };
}

function messageOf(error, isObject) {
  if (!isObject) return String(error);
  // QuickJS để trống câu lỗi của `Promise.any`.
  if (error.name === 'AggregateError' && !error.message) return 'All promises were rejected';
  if (typeof error.message === 'string') return error.message;
  try {
    return JSON.stringify(require('#inspect').encode(error));
  } catch {
    return Object.prototype.toString.call(error);
  }
}

function userFrames(stack) {
  if (typeof stack !== 'string') return [];
  const out = [];
  // Khung trên cùng có thể là hàm có sẵn như `map`, lúc đó vị trí của người dùng không phải chỗ gọi sai.
  for (const [depth, text] of stack.split('\n').entries()) {
    const at = text.lastIndexOf(`${file}:`);
    if (at < 0) continue;
    const [line, column] = text.slice(at + file.length + 1).split(':').map((part) => parseInt(part, 10));
    const caller = /^\s*at (.+?) \($/.exec(text.slice(0, at))?.[1];
    out.push({ isTop: depth === 0, caller, line, column: line === 1 ? firstLineColumn(column) : column });
  }
  return out;
}

// Ở dòng đầu của file, QuickJS có lúc tính cột từ 0 và có lúc từ 1. Rơi vào giữa hai từ thì cột đúng là cột kế tiếp.
// Khung không rõ vị trí thì trỏ vào mã bọc, coi như ở đầu dòng.
function firstLineColumn(column) {
  const at = Math.max(1, column - columnsBefore);
  const isWord = (index) => /[\w$\u0080-\uffff]/.test(lines[0][index] ?? '');
  return !isWord(at - 1) && isWord(at) ? at + 1 : at;
}

function show({ caller, line, column }) {
  const place = `${file}:${line}${Number.isNaN(column) ? '' : `:${column}`}`;
  return caller && caller !== '<anonymous>' ? `    at ${caller} (${place})` : `    at ${place}`;
}

// Câu lỗi của QuickJS và câu tương ứng của V8, theo loại lỗi.
const rules = {
  TypeError: [
    [/^cannot read property 'Symbol.iterator' of (null|undefined)$/, (_, value) => `${value} is not iterable`],
    [/^cannot read property '(.*)' of (null|undefined)$/, (_, key, value) => `Cannot read properties of ${value} (reading '${key}')`],
    [/^cannot set property '(.*)' of (null|undefined)$/, (_, key, value) => `Cannot set properties of ${value} (setting '${key}')`],
    [/^'(.*)' is read-only$/, () => 'Assignment to constant variable.'],
  ],
  ReferenceError: [[/^(.*) is not initialized$/, (_, name) => `Cannot access '${name.replace(/'/g, '')}' before initialization`]],
  InternalError: [[/^out of memory$/, () => OUT_OF_MEMORY.message]],
};

function rewrite(name, message, frame) {
  // Lỗi nằm ở mã bọc phía sau nghĩa là script còn thiếu dấu đóng.
  if (name === 'SyntaxError' && frame?.line > lines.length) return 'Unexpected end of input';
  if (name === 'TypeError' && message === 'not a function') {
    const callee = frame?.isTop ? calleeAt(frame) : undefined;
    if (!callee) return 'giá trị được gọi không phải là hàm';
    return `${callee.name} is not a ${callee.isNew ? 'constructor' : 'function'}`;
  }
  const found = (rules[name] ?? []).find(([pattern]) => pattern.test(message));
  return found ? message.replace(...found) : message;
}

// Các lớp lỗi mà QuickJS tự ném ra với câu chữ của nó.
const engineErrors = [TypeError, ReferenceError, SyntaxError, InternalError].map((kind) => kind.prototype);

// Lỗi do người dùng tự tạo thì câu chữ là của họ. Đó là object thường, object của một lớp họ viết ra, hoặc lỗi
// có vị trí là chỗ gọi hàm tạo lỗi.
function isUserMade(error, frame) {
  if (!engineErrors.includes(Object.getPrototypeOf(error))) return true;
  const text = lines[frame?.line - 1]?.slice(frame.column - 1) ?? '';
  return /^(?:new\s+)?(?:[\w$]+\.)*[\w$]*(?:Error|Exception)\s*\(/.test(text);
}

// QuickJS chỉ nói "not a function", vị trí lỗi trỏ vào đầu tên được gọi. Chỗ nào không chắc thì trả về
// undefined: chỉ sai tên hàm còn tệ hơn là không nói tên.
function calleeAt({ line, column }) {
  const text = lines[line - 1] ?? '';
  const [, member, chained] = /^([\w$]+(?:\[[^\]]*\])*)\s*(?=\()(?:\([^()]*\)\s*(\())?/.exec(text.slice(column - 1)) ?? [];
  if (!member || chained) return undefined;
  const before = text.slice(0, column - 1);
  const [owner] = /(?:[\w$]+(?:\([^()]*\)|\[[^\]]*\])*\??\.)*$/.exec(before);
  const isNew = /\bnew\s+$/.test(before.slice(0, before.length - owner.length));
  return { name: owner.replace(/\([^()]*\)/g, '(...)') + member, isNew };
}

module.exports = { setup, make, describe, OUT_OF_MEMORY };
