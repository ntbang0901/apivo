// Turns anything a script throws into { name, message, stack }: the stack keeps only the user's frames, and QuickJS
// messages are rewritten into the familiar V8 ones.

// The code of the scripts that ran, by file name. An earlier script may leave functions for later ones to call, and an
// error in such a function has to point at its own line.
const sources = new Map();
// A collection with thousands of requests cannot keep all of them; past this the oldest script is dropped.
const MAX_SOURCES = 500;
let isMemoryFull = () => false;
let memoryProblem = () => '';

// Built in advance, because when out of memory even the built-ins `describe` uses may fail.
const OUT_OF_MEMORY = { name: 'InternalError', message: 'the script went over the memory limit', stack: 'InternalError: the script went over the memory limit' };

const { get: rawStack, set: keepStack } = Object.getOwnPropertyDescriptor(Error.prototype, 'stack');

// Makes `error.stack` and `JSON.stringify(error)` behave as scripts expect. QuickJS only writes the frames into `stack`,
// while scripts often print it to see which error it was.
function install(native) {
  ({ isMemoryFull, memoryProblem } = native);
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
  // `columnsBefore` is the length of the wrapper code before the user's first line.
  if (sources.get(file)?.source === source) return;
  // Delete first so an old name is moved to the end too.
  sources.delete(file);
  sources.set(file, { source, columnsBefore, lines: undefined });
  if (sources.size > MAX_SOURCES) sources.delete(sources.keys().next().value);
}

function linesOf(file) {
  const known = sources.get(file);
  known.lines ??= known.source.split('\n');
  return known.lines;
}

// Errors of the framework itself. Each property is defined separately because a script may have frozen `Error.prototype`.
function make(name, message, stack = '') {
  const error = new Error(message);
  for (const [key, value] of [['name', name], ['stack', stack]]) {
    Object.defineProperty(error, key, { value, writable: true, configurable: true });
  }
  return error;
}

function describe(error) {
  // QuickJS throws null when there is no room left to create the error object.
  if (error === null && isMemoryFull()) return OUT_OF_MEMORY;
  try {
    return explain(error);
  } catch {
    // Reading an object thrown by a script may run the script's code, and that code can throw too.
    const message = 'the script threw a value that cannot be read';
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
  // QuickJS leaves the message of `Promise.any` empty.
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
    // A plain object, not an Error.
    return error.stack;
  }
}

function userFrames(stack) {
  if (typeof stack !== 'string') return [];
  const out = [];
  // The top frame may be a built-in such as `map`; then the user's position is not the faulty call.
  const frames = stack.split('\n').filter((text) => /^\s*at /.test(text));
  for (const [depth, text] of frames.entries()) {
    const [, place, line, column] = /^\s*at (.*?):(\d+)(?::(\d+))?\)?$/.exec(text) ?? [];
    const found = place && placeOf(place);
    if (found) out.push({ ...found, isTop: depth === 0, line: Number(line), column: realColumn(found.file, Number(line), Number(column)) });
  }
  return out;
}

// `function name (file name` or only the file name. A file name is a request name, so it may contain parentheses.
function placeOf(place) {
  if (sources.has(place)) return { file: place };
  for (let at = place.indexOf(' ('); at >= 0; at = place.indexOf(' (', at + 1)) {
    const file = place.slice(at + 2);
    if (sources.has(file)) return { file, caller: place.slice(0, at) };
  }
  return undefined;
}

// QuickJS counts columns in UTF-8 bytes, while JavaScript strings count UTF-16 units.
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
  // A column past the end of the line keeps its distance.
  return at + 1 + Math.max(0, column - 1 - bytes);
}

// On the first line of a file QuickJS sometimes counts columns from 0 and sometimes from 1. Landing between two words, the right column is the next one.
function firstLineColumn(text, at) {
  const isWord = (index) => /[\w$\u0080-\uffff]/.test(text[index] ?? '');
  return !isWord(at - 1) && isWord(at) ? at + 1 : at;
}

function show({ file, caller, line, column }) {
  const place = `${file}:${line}${Number.isNaN(column) ? '' : `:${column}`}`;
  return caller && caller !== '<anonymous>' ? `    at ${caller} (${place})` : `    at ${place}`;
}

// QuickJS messages and the matching V8 ones, by error kind.
const rules = {
  TypeError: [
    [/^cannot read property 'Symbol.iterator' of (null|undefined)$/, (_, value) => `${value} is not iterable`],
    [/^cannot read property '(.*)' of (null|undefined)$/, (_, key, value) => `Cannot read properties of ${value} (reading '${key}')`],
    [/^cannot set property '(.*)' of (null|undefined)$/, (_, key, value) => `Cannot set properties of ${value} (setting '${key}')`],
    [/^'(.*)' is read-only$/, () => 'Assignment to constant variable.'],
  ],
  ReferenceError: [[/^(.*) is not initialized$/, (_, name) => `Cannot access '${name.replace(/'/g, '')}' before initialization`]],
  InternalError: [[/^out of memory$/, () => memoryProblem()]],
};

function rewrite(name, message, frame) {
  // An error in the wrapper code after the script means the script is missing a closing bracket.
  if (name === 'SyntaxError' && frame && frame.line > linesOf(frame.file).length) return 'Unexpected end of input';
  if (name === 'TypeError' && message === 'not a function') {
    const callee = frame?.isTop ? calleeAt(frame) : undefined;
    if (!callee) return 'the called value is not a function';
    return `${callee.name} is not a ${callee.isNew ? 'constructor' : 'function'}`;
  }
  const found = (rules[name] ?? []).find(([pattern]) => pattern.test(message));
  return found ? message.replace(...found) : message;
}

// The error classes QuickJS throws itself, with its own wording.
const engineErrors = [TypeError, ReferenceError, SyntaxError, InternalError].map((kind) => kind.prototype);

// An error the user creates has their wording. That is a plain object, an object of a class they wrote, or an error
// whose position is the call of an error constructor.
function isUserMade(error, frame) {
  if (!engineErrors.includes(Object.getPrototypeOf(error))) return true;
  const text = frame ? textAt(frame).after : '';
  return /^(?:new\s+)?(?:[\w$]+\.)*[\w$]*(?:Error|Exception)\s*\(/.test(text);
}

// QuickJS only says "not a function", with the position at the start of the called name. When unsure, return
// undefined: naming the wrong function is worse than naming none.
function calleeAt(frame) {
  const { before, after } = textAt(frame);
  const [, member, chained] = /^([\w$]+(?:\[[^\]]*\])*)\s*(?=\()(?:\([^()]*\)\s*(\())?/.exec(after) ?? [];
  if (!member || chained) return undefined;
  const [owner] = /(?:[\w$]+(?:\([^()]*\)|\[[^\]]*\])*\??\.)*$/.exec(before);
  // Reaching the start of the inspected slice may have cut part of the name.
  if (owner.length === NEARBY) return undefined;
  const isNew = /\bnew\s+$/.test(before.slice(0, before.length - owner.length));
  return { name: owner.replace(/\([^()]*\)/g, '(...)') + member, isNew };
}

// Minified scripts sit on one long line, so only the part near the error is looked at.
const NEARBY = 300;

function textAt({ file, line, column }) {
  const text = linesOf(file)[line - 1] ?? '';
  const at = Number.isNaN(column) ? 0 : column - 1;
  return { before: text.slice(Math.max(0, at - NEARBY), at), after: text.slice(at, at + NEARBY) };
}

module.exports = { install, addSource, make, describe, OUT_OF_MEMORY };
