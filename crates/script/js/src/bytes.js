// Byte của body. Rust giữ dữ liệu, JavaScript chỉ lấy khi cần: phần lớn script không đọc body thô.
// Nguồn là một trong ba: `{ handle }` (body do Rust giữ), ArrayBuffer, hoặc mảng byte.
const sources = new WeakMap();

let native;

// Body nằm ở phía Rust, ngoài tầm của bộ dọn rác, nên phải báo khi không còn ai dùng.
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

// Gắn `stream` kiểu lười: chỉ sao chép byte sang JavaScript ở lần đọc đầu tiên.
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
