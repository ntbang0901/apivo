const { define, need, bytes, options } = require('web/idl');
const { encode, decoder } = native('encoding');

class TextEncoder {
  // This private field makes the functions throw when called on another object, as the standard
  // requires.
  #self = this;

  get encoding() {
    return this.#self && 'utf-8';
  }

  encode(input = '') {
    this.#self;
    return encode(`${input}`.toWellFormed());
  }

  encodeInto(source, destination) {
    this.#self;
    need(arguments, 2, 'encodeInto');
    const text = `${source}`;
    if (!(destination instanceof Uint8Array)) throw new TypeError('encodeInto can only write into a Uint8Array');
    // Each UTF-16 unit gives at least one byte, so what lies past this position cannot fit.
    let head = text.slice(0, destination.length);
    if (head.length < text.length && head.length && /[\ud800-\udbff]$/.test(head)) head = text.slice(0, head.length + 1);
    let read = 0, written = 0;
    for (const char of head) {
      const code = char.codePointAt(0);
      const size = code < 0x80 ? 1 : code < 0x800 ? 2 : code < 0x10000 ? 3 : 4;
      if (written + size > destination.length) break;
      read += char.length;
      written += size;
    }
    destination.set(encode(text.slice(0, read).toWellFormed()));
    return { read, written };
  }
}
define(TextEncoder);

class TextDecoder {
  #encoding;
  #fatal;
  #ignoreBOM;
  #decode;

  constructor(label = 'utf-8', init = undefined) {
    const name = `${label}`.toWellFormed();
    const { fatal, ignoreBOM } = options(init);
    this.#fatal = Boolean(fatal);
    this.#ignoreBOM = Boolean(ignoreBOM);
    const found = decoder(name, this.#fatal, this.#ignoreBOM);
    if (!found) throw new RangeError('Encoding "' + name + '" is not supported');
    [this.#encoding, this.#decode] = found;
  }

  get encoding() {
    return this.#encoding;
  }

  get fatal() {
    return this.#fatal;
  }

  get ignoreBOM() {
    return this.#ignoreBOM;
  }

  decode(input = undefined, init = undefined) {
    const run = this.#decode;
    return run(input === undefined ? new Uint8Array() : bytes(input), Boolean(options(init).stream));
  }
}
define(TextDecoder);

module.exports = { TextEncoder, TextDecoder };
