const { define, need, isBufferSource, bytes } = require('web/idl');
const { TransformStream } = require('web/streams');
const { TextDecoder } = require('web/encoding');
const { encode } = native('encoding');
const { codec } = native('compression');

class TextEncoderStream {
  #stream;

  constructor() {
    // The first half of a character outside the BMP can sit at the end of this chunk, the second
    // half at the start of the next.
    let pending = '';
    this.#stream = new TransformStream({
      transform(chunk, controller) {
        const text = pending + `${chunk}`;
        const cut = /[\ud800-\udbff]$/.test(text) ? text.length - 1 : text.length;
        pending = text.slice(cut);
        if (cut) controller.enqueue(encode(text.slice(0, cut).toWellFormed()));
      },
      flush(controller) {
        if (pending) controller.enqueue(encode('\ufffd'));
      },
    });
  }

  get encoding() { return this.#stream && 'utf-8'; }
  get readable() { return this.#stream.readable; }
  get writable() { return this.#stream.writable; }
}
define(TextEncoderStream);

class TextDecoderStream {
  #decoder;
  #stream;

  constructor(label = 'utf-8', options = undefined) {
    const decoder = (this.#decoder = new TextDecoder(label, options));
    this.#stream = new TransformStream({
      transform(chunk, controller) {
        const text = decoder.decode(chunk, { stream: true });
        if (text) controller.enqueue(text);
      },
      flush(controller) {
        const text = decoder.decode();
        if (text) controller.enqueue(text);
      },
    });
  }

  get encoding() { return this.#decoder.encoding; }
  get fatal() { return this.#decoder.fatal; }
  get ignoreBOM() { return this.#decoder.ignoreBOM; }
  get readable() { return this.#stream.readable; }
  get writable() { return this.#stream.writable; }
}
define(TextDecoderStream);

const byteStream = (format, compress) => {
  const step = codec(`${format}`, compress);
  // Take only a small piece per turn, so a small compressed file that expands hugely hits the
  // script's memory limit rather than the machine's.
  const run = (controller, chunk, finish) => {
    for (let out = step(chunk, finish); out; out = step(undefined, finish)) controller.enqueue(out);
  };
  return new TransformStream({
    transform(chunk, controller) {
      if (!isBufferSource(chunk)) throw new TypeError('Each chunk must be an ArrayBuffer, TypedArray or DataView');
      run(controller, bytes(chunk), false);
    },
    flush(controller) {
      run(controller, undefined, true);
    },
  });
};

class CompressionStream {
  #stream;

  constructor(format) {
    need(arguments, 1, 'CompressionStream');
    this.#stream = byteStream(format, true);
  }

  get readable() { return this.#stream.readable; }
  get writable() { return this.#stream.writable; }
}
define(CompressionStream);

class DecompressionStream {
  #stream;

  constructor(format) {
    need(arguments, 1, 'DecompressionStream');
    this.#stream = byteStream(format, false);
  }

  get readable() { return this.#stream.readable; }
  get writable() { return this.#stream.writable; }
}
define(DecompressionStream);

module.exports = { TextEncoderStream, TextDecoderStream, CompressionStream, DecompressionStream };
