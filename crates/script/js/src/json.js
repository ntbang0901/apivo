// JSON.parse with an error message giving line and column. A successful read is still the original JSON.parse;
// only on failure is the string scanned again to find the mistake.
const nativeParse = JSON.parse;
const SNIPPET = 79;

class JSONError extends SyntaxError {
  constructor(problem, text, line, column) {
    super(line === undefined ? problem : `${problem} at ${line}:${column}\n${snippet(text, line, column)}`);
    Object.defineProperty(this, 'name', { value: 'JSONError', configurable: true, writable: true });
    if (line !== undefined) for (const [key, value] of [['column', column], ['row', line]]) this[key] = value;
  }
}

function snippet(text, line, column) {
  const content = (text.split('\n')[line - 1] ?? '').replace(/\r$/, '');
  const from = column > SNIPPET ? column - 70 : 0;
  return `${content.slice(from, from + SNIPPET)}\n${' '.repeat(Math.max(0, Math.min(column - 1, content.length) - from))}^`;
}

function parseJson(input, reviver) {
  const text = typeof input === 'string' && input.charCodeAt(0) === 0xfeff ? input.slice(1) : input;
  try {
    return nativeParse(text, reviver);
  } catch (error) {
    // Errors from the user's own reviver are left as they are.
    if (!(error instanceof SyntaxError)) throw error;
    if (text === undefined) throw new JSONError('"undefined" is not valid JSON');
    throw locate(String(text), error);
  }
}

function locate(text, original) {
  let at = 0;
  const fail = (problem, position = at, past = 0) => {
    const before = text.slice(0, position).split('\n');
    throw new JSONError(problem, text, before.length, before.at(-1).length + 1 + past);
  };
  // Some cases point at the character right after the wrong one and still count as the same line: then `past` is 1.
  const unexpected = (position = at, past = 0) => {
    const token = text[position + past];
    if (token === undefined) fail('Unexpected end of input', position, past);
    const quoted = JSON.stringify(token).slice(1, -1).replace(/^\\"$/, '"').replace("'", "\\'");
    fail(`Unexpected token '${quoted}'`, position, past);
  };
  const space = () => {
    while (at < text.length && ' \t\r\n'.includes(text[at])) at += 1;
  };
  const string = () => {
    at += 1;
    while (text[at] !== '"') {
      if (at >= text.length) unexpected();
      const unit = text.charCodeAt(at);
      if (unit === 10) unexpected(at, 1);
      if (unit < 32) fail('Unexpected control character');
      if (text[at] === '\\') {
        at += 1;
        if (at >= text.length) unexpected();
        if (text[at] === 'u') {
          for (let digits = 0; digits < 4; digits += 1) {
            at += 1;
            if (!/[0-9a-f]/i.test(text[at] ?? '')) fail('Bad escape sequence');
          }
        } else if (!'"\\/bfnrt'.includes(text[at])) unexpected();
      }
      at += 1;
    }
    at += 1;
  };
  const number = () => {
    const [found] = /^-?\d*(\.\d*)?([eE][+-]?\d*)?/.exec(text.slice(at, at + 400));
    if (/^-?(0|[1-9]\d*)(\.\d+)?([eE][+-]?\d+)?$/.test(found)) {
      at += found.length;
      return;
    }
    if (/^-?0\d/.test(found)) unexpected(at + found.indexOf('0') + 1);
    if (/^-?\d*\.$|^-?\./.test(found)) fail(`Non-json numeric literal - "${found}"`, at + found.length - 1);
    fail(`Bad numeric literal - "${found}"`, found === '-' ? at : at + found.length);
  };
  const container = (close, item) => {
    at += 1;
    space();
    if (text[at] === close) {
      at += 1;
      return;
    }
    for (;;) {
      item();
      space();
      if (text[at] === close) {
        at += 1;
        return;
      }
      if (text[at] !== ',') unexpected(at, close === '}' ? 1 : 0);
      at += 1;
      space();
      if (text[at] === close) fail(`Trailing comma in ${close === '}' ? 'object' : 'array'}`);
    }
  };
  const pair = () => {
    if (text[at] !== '"') unexpected();
    const from = at;
    string();
    const key = nativeParse(text.slice(from, at));
    space();
    if (text[at] !== ':') unexpected();
    at += 1;
    space();
    if (at >= text.length || '},]+'.includes(text[at])) fail(`No value found for key ${key}`);
    value(`No value found for key ${key}`);
  };
  const element = (missing) => {
    if (text[at] === ',') fail('Elisions are not supported', at + 1);
    // Cut off right after `[` or a comma, it reports the thing holding this array as missing.
    if (at >= text.length && '[,'.includes(text.at(-1))) fail(missing ?? 'Unexpected end of input');
    value();
  };
  const value = (missing) => {
    space();
    const first = text[at];
    if (first === '{') container('}', pair);
    else if (first === '[') container(']', () => element(missing));
    else if (first === '"') string();
    else if (first === '-' || first === '.' || (first >= '0' && first <= '9')) number();
    else {
      const word = ['true', 'false', 'null'].find((known) => text.startsWith(known, at));
      if (!word) unexpected();
      at += word.length;
    }
  };

  try {
    if (text === '') fail('No data, empty input');
    space();
    if (at >= text.length) fail('No data, only a whitespace');
    value('No data, only a whitespace');
    space();
    if (at < text.length) unexpected();
  } catch (error) {
    if (error instanceof JSONError) return error;
    // Nested too deeply for this scanner: returning the engine's error beats returning nothing.
    return original;
  }
  return original;
}

function install() {
  const parse = { parse: (text, reviver) => parseJson(text, reviver) }.parse;
  Object.defineProperty(globalThis.JSON, 'parse', { value: parse, writable: true, configurable: true });
}

module.exports = { parseJson, JSONError, install };
