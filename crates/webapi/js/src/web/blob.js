const { define, need, usv, bytes, options, isBufferSource } = require('web/idl');
const { encode, decoder } = native('encoding');

const secret = {};
const CHUNK = 65536;
let bytesOf;

const collect = (parts, endings) => {
  const chunks = [];
  for (const part of parts) {
    if (isBufferSource(part)) chunks.push(bytes(part));
    else if (part instanceof Blob) chunks.push(bytesOf(part));
    else {
      const text = usv(part);
      chunks.push(encode(endings === 'native' ? text.replace(/\r\n?/g, '\n') : text));
    }
  }
  const out = new Uint8Array(chunks.reduce((n, c) => n + c.length, 0));
  let at = 0;
  for (const c of chunks) {
    out.set(c, at);
    at += c.length;
  }
  return out;
};

const normalizeType = type => (/^[\x20-\x7e]*$/.test(type) ? type.toLowerCase() : '');

// Chuẩn làm tròn về số nguyên gần nhất, còn subarray() thì cắt bỏ phần lẻ. Số giữa hai số nguyên về phía số chẵn.
const position = value => {
  const n = Number(value), near = Math.round(n);
  return near - n === 0.5 && near % 2 !== 0 ? near - 1 : near;
};

class Blob {
  // Không bao giờ bị sửa, nên slice() dùng chung vùng nhớ được.
  #bytes;
  #type;

  static {
    bytesOf = blob => blob.#bytes;
  }

  constructor(parts = [], init = undefined) {
    if (parts === secret) {
      this.#bytes = arguments[1];
      this.#type = arguments[2];
      return;
    }
    if (parts === null || typeof parts !== 'object' || typeof parts[Symbol.iterator] !== 'function') {
      throw new TypeError('Blob cần một mảng các phần');
    }
    const { endings: ending = 'transparent', type = '' } = options(init);
    const endings = usv(ending);
    if (endings !== 'transparent' && endings !== 'native') throw new TypeError('endings phải là "transparent" hoặc "native"');
    this.#type = normalizeType(`${type}`);
    this.#bytes = collect(parts, endings);
  }

  get size() { return this.#bytes.length; }
  get type() { return this.#type; }

  slice(start = 0, end = this.#bytes.length, type = '') {
    return new Blob(secret, this.#bytes.subarray(position(start), position(end)), normalizeType(`${type}`));
  }

  stream() {
    const data = this.#bytes;
    let at = 0;
    const { ReadableStream } = require('web/streams');
    return new ReadableStream({
      type: 'bytes',
      pull(controller) {
        if (at < data.length) controller.enqueue(data.slice(at, (at += CHUNK)));
        if (at >= data.length) {
          controller.close();
          controller.byobRequest?.respond(0);
        }
      },
    });
  }

  textStream() {
    const { TextDecoderStream } = require('web/transform_streams');
    return this.stream().pipeThrough(new TextDecoderStream());
  }

  async text() { return decoder('utf-8', false, false)[1](this.#bytes, false); }
  async arrayBuffer() { return this.#bytes.slice().buffer; }
  async bytes() { return this.#bytes.slice(); }
}
define(Blob, blob => blob.slice(0, blob.size, blob.type));

class File extends Blob {
  #name;
  #lastModified;

  constructor(parts, name, init = undefined) {
    need(arguments, 2, 'File');
    super(parts, init);
    this.#name = usv(name);
    const { lastModified = Date.now() } = options(init);
    this.#lastModified = Math.trunc(Number(lastModified)) || 0;
  }

  get name() { return this.#name; }
  get lastModified() { return this.#lastModified; }
}
define(File, file => new File([file], file.name, { type: file.type, lastModified: file.lastModified }));

module.exports = { Blob, File };
