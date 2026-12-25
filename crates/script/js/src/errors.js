// Đổi mọi thứ script ném ra thành { name, message, stack }: stack chỉ còn khung của người dùng, và câu lỗi
// của QuickJS được viết lại theo câu quen thuộc của V8.

// Mã của các script đã chạy, theo tên file. Script trước có thể để lại hàm cho script sau gọi, và lỗi trong hàm đó
// phải chỉ đúng dòng của nó.
const sources = new Map();
// Collection vài nghìn request thì không giữ hết được; quá mức này thì bỏ script cũ nhất.
const MAX_SOURCES = 500;
let isMemoryFull = () => false;
let memoryLimit = () => 0;

// Dựng sẵn, vì lúc hết bộ nhớ thì cả những hàm có sẵn mà `describe` dùng cũng có thể hỏng.
const OUT_OF_MEMORY = { name: 'InternalError', message: 'script dùng quá giới hạn bộ nhớ', stack: 'InternalError: script dùng quá giới hạn bộ nhớ' };

const { get: rawStack, set: keepStack } = Object.getOwnPropertyDescriptor(Error.prototype, 'stack');

// Cho `error.stack` và `JSON.stringify(error)` giống Postman. QuickJS chỉ ghi các khung vào `stack`, còn script hay
// in nó ra để xem lỗi gì.
function install(native) {
  ({ isMemoryFull, memoryLimit } = native);
  Object.defineProperty(Error.prototype, 'stack', {
    configurable: true,
    get() {
      const stack = rawStack.call(this);
      if (typeof stack !== 'string' || (stack && !/^\s+at /.test(stack))) return stack;
      const { name = 'Error' } = Object.getPrototypeOf(this);
      const { message } = this;
      return `${message ? `${name}: ${message}` : name}\n${stack}`;
    },
    set(value) {
      keepStack.call(this, value);
    },
  });
  Object.defineProperty(Error.prototype, 'toJSON', {
    configurable: true,
    enumerable: true,
    writable: true,
    value() {
      return { type: 'Error', name: this.name, message: this.message };
    },
  });
}

function addSource({ file, source, columnsBefore }) {
  // `columnsBefore` là độ dài mã bọc đứng trước dòng đầu của người dùng.
  if (sources.get(file)?.source === source) return;
  // Xóa trước để tên cũ cũng được xếp lại vào cuối.
  sources.delete(file);
  sources.set(file, { source, columnsBefore, lines: undefined });
  if (sources.size > MAX_SOURCES) sources.delete(sources.keys().next().value);
}

function linesOf(file) {
  const known = sources.get(file);
  known.lines ??= known.source.split('\n');
  return known.lines;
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
  const frames = isObject ? userFrames(stackOf(error)) : [];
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

function stackOf(error) {
  try {
    return Object.hasOwn(error, 'stack') ? error.stack : rawStack.call(error);
  } catch {
    // Object thường, không phải Error.
    return error.stack;
  }
}

function userFrames(stack) {
  if (typeof stack !== 'string') return [];
  const out = [];
  // Khung trên cùng có thể là hàm có sẵn như `map`, lúc đó vị trí của người dùng không phải chỗ gọi sai.
  const frames = stack.split('\n').filter((text) => /^\s*at /.test(text));
  for (const [depth, text] of frames.entries()) {
    const [, place, line, column] = /^\s*at (.*?):(\d+)(?::(\d+))?\)?$/.exec(text) ?? [];
    const found = place && placeOf(place);
    if (found) out.push({ ...found, isTop: depth === 0, line: Number(line), column: realColumn(found.file, Number(line), Number(column)) });
  }
  return out;
}

// `tên hàm (tên file` hoặc chỉ có tên file. Tên file là tên request nên cũng có thể chứa dấu ngoặc.
function placeOf(place) {
  if (sources.has(place)) return { file: place };
  for (let at = place.indexOf(' ('); at >= 0; at = place.indexOf(' (', at + 1)) {
    const file = place.slice(at + 2);
    if (sources.has(file)) return { file, caller: place.slice(0, at) };
  }
  return undefined;
}

// QuickJS đếm cột theo byte UTF-8, còn chuỗi của JavaScript đếm theo đơn vị UTF-16.
function realColumn(file, line, column) {
  if (Number.isNaN(column)) return column;
  const text = linesOf(file)[line - 1] ?? '';
  const at = columnInText(text, line === 1 ? Math.max(1, column - sources.get(file).columnsBefore) : column);
  return line === 1 ? firstLineColumn(text, at) : at;
}

function columnInText(text, column) {
  let bytes = 0;
  let at = 0;
  while (at < text.length && bytes < column - 1) {
    const unit = text.charCodeAt(at);
    const isPair = unit >= 0xd800 && unit < 0xdc00;
    bytes += unit < 0x80 ? 1 : unit < 0x800 ? 2 : isPair ? 4 : 3;
    at += isPair ? 2 : 1;
  }
  // Cột nằm ngoài dòng thì giữ nguyên khoảng cách.
  return at + 1 + Math.max(0, column - 1 - bytes);
}

// Ở dòng đầu của file, QuickJS có lúc tính cột từ 0 và có lúc từ 1. Rơi vào giữa hai từ thì cột đúng là cột kế tiếp.
function firstLineColumn(text, at) {
  const isWord = (index) => /[\w$\u0080-\uffff]/.test(text[index] ?? '');
  return !isWord(at - 1) && isWord(at) ? at + 1 : at;
}

function show({ file, caller, line, column }) {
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
  InternalError: [[/^out of memory$/, () => `${OUT_OF_MEMORY.message} (${memoryLimit()} MB)`]],
};

function rewrite(name, message, frame) {
  // Lỗi nằm ở mã bọc phía sau nghĩa là script còn thiếu dấu đóng.
  if (name === 'SyntaxError' && frame && frame.line > linesOf(frame.file).length) return 'Unexpected end of input';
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
  const text = frame ? textAt(frame).after : '';
  return /^(?:new\s+)?(?:[\w$]+\.)*[\w$]*(?:Error|Exception)\s*\(/.test(text);
}

// QuickJS chỉ nói "not a function", vị trí lỗi trỏ vào đầu tên được gọi. Chỗ nào không chắc thì trả về
// undefined: chỉ sai tên hàm còn tệ hơn là không nói tên.
function calleeAt(frame) {
  const { before, after } = textAt(frame);
  const [, member, chained] = /^([\w$]+(?:\[[^\]]*\])*)\s*(?=\()(?:\([^()]*\)\s*(\())?/.exec(after) ?? [];
  if (!member || chained) return undefined;
  const [owner] = /(?:[\w$]+(?:\([^()]*\)|\[[^\]]*\])*\??\.)*$/.exec(before);
  // Chạm đầu đoạn được xem thì có thể đã cắt mất một phần tên.
  if (owner.length === NEARBY) return undefined;
  const isNew = /\bnew\s+$/.test(before.slice(0, before.length - owner.length));
  return { name: owner.replace(/\([^()]*\)/g, '(...)') + member, isNew };
}

// Script đã nén nằm trọn trên một dòng dài, nên chỉ xem phần gần chỗ lỗi.
const NEARBY = 300;

function textAt({ file, line, column }) {
  const text = linesOf(file)[line - 1] ?? '';
  const at = Number.isNaN(column) ? 0 : column - 1;
  return { before: text.slice(Math.max(0, at - NEARBY), at), after: text.slice(at, at + NEARBY) };
}

module.exports = { install, addSource, make, describe, OUT_OF_MEMORY };
