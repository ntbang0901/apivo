// The bytes of a body. Rust holds the data and JavaScript only takes it when needed: most scripts never read the raw body.
// The source is one of: `{ handle }` (held by Rust), an ArrayBuffer, or an array of bytes.
const sources = new WeakMap();

let native;

// The body is on the Rust side, out of the garbage collector's sight, so it has to be told when nobody uses it.
const forgotten = new FinalizationRegistry((handle) => native.dropBody(handle));

function hostBody(handle, size) {
  const source = { handle, size };
  forgotten.register(source, handle);
  return source;
}

function toBytes(source) {
  if (source === undefined || source === null) return undefined;
  if (typeof source.handle === 'number') return new Uint8Array(native.bodyBytes(source.handle));
  if (source instanceof ArrayBuffer) return new Uint8Array(source);
  if (Array.isArray(source.data)) return Uint8Array.from(source.data);
  if (typeof source === 'string') return Uint8Array.from(unescape(encodeURIComponent(source)), (c) => c.charCodeAt(0));
  return ArrayBuffer.isView(source) ? source : Uint8Array.from(source);
}

function asBuffer(data) {
  const Buffer = globalThis.Buffer;
  return typeof Buffer?.from === 'function' ? Buffer.from(data.buffer, data.byteOffset, data.byteLength) : data;
}

// Attaches `stream` lazily: bytes are only copied into JavaScript on first read.
function lazyStream(owner, source) {
  sources.set(owner, source);
  Object.defineProperty(owner, 'stream', {
    configurable: true,
    enumerable: true,
    get() {
      const value = asBuffer(toBytes(source));
      Object.defineProperty(owner, 'stream', { value, writable: true, enumerable: true, configurable: true });
      return value;
    },
    set(value) {
      sources.set(owner, value);
      Object.defineProperty(owner, 'stream', { value, writable: true, enumerable: true, configurable: true });
    },
  });
}

function sizeOf(owner) {
  const source = sources.get(owner) ?? owner;
  if (typeof source?.size === 'number') return source.size;
  return toBytes(source instanceof ArrayBuffer || ArrayBuffer.isView(source) || source?.data ? source : undefined)?.byteLength;
}

function textOf(owner, charset) {
  const source = sources.get(owner);
  if (source === undefined) return undefined;
  if (typeof source.handle === 'number') return native.bodyText(source.handle, charset ?? '');
  const data = toBytes(source);
  return native.decode(data.buffer.slice(data.byteOffset, data.byteOffset + data.byteLength), charset ?? '');
}

function base64Of(owner) {
  const source = sources.get(owner) ?? owner.text?.();
  const data = toBytes(source) ?? new Uint8Array();
  return native.base64(data.buffer.slice(data.byteOffset, data.byteOffset + data.byteLength));
}

module.exports = {
  hostBody,
  lazyStream,
  sizeOf,
  textOf,
  base64Of,
  toBytes,
  setNative(api) {
    native = api;
  },
};
