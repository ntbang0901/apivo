//# instances report their class through toString
//! Node forgets to name TextEncoderStream and TextDecoderStream; here they follow Web IDL.
//= ["[object URL]", "[object URLSearchParams]", "[object TextEncoder]", "[object TextDecoder]", "[object Blob]", "[object File]", "[object FormData]", "[object Event]", "[object CustomEvent]", "[object EventTarget]", "[object AbortController]", "[object AbortSignal]", "[object Crypto]", "[object SubtleCrypto]", "[object ReadableStream]", "[object WritableStream]", "[object TransformStream]", "[object TextEncoderStream]", "[object TextDecoderStream]", "[object CompressionStream]", "[object DecompressionStream]", "[object CountQueuingStrategy]", "[object ReadableStreamDefaultReader]"]
const t = x => Object.prototype.toString.call(x); return [new URL('http://a'), new URLSearchParams(), new TextEncoder(), new TextDecoder(), new Blob([]), new File([], 'a'), new FormData(), new Event('a'), new CustomEvent('a'), new EventTarget(), new AbortController(), new AbortController().signal, crypto, crypto.subtle, new ReadableStream(), new WritableStream(), new TransformStream(), new TextEncoderStream(), new TextDecoderStream(), new CompressionStream('gzip'), new DecompressionStream('gzip'), new CountQueuingStrategy({ highWaterMark: 1 }), new ReadableStream().getReader()].map(t);
//# classes keep their names and arity
return [URL, URLSearchParams, TextEncoder, TextDecoder, Blob, File, FormData, Event, CustomEvent, EventTarget, AbortController, AbortSignal, Crypto, SubtleCrypto, CryptoKey, ReadableStream, WritableStream, TransformStream, CompressionStream, DecompressionStream, TextEncoderStream, TextDecoderStream, ReadableByteStreamController, ReadableStreamBYOBReader, ReadableStreamBYOBRequest, ReadableStreamDefaultController, ReadableStreamDefaultReader, TransformStreamDefaultController, WritableStreamDefaultController, WritableStreamDefaultWriter, ByteLengthQueuingStrategy, CountQueuingStrategy].map(c => [c.name, typeof c, typeof c.prototype]);
//# instances own no enumerable properties
return [new URL('http://a'), new URLSearchParams('a=1'), new TextDecoder(), new Blob(['a']), new FormData(), new EventTarget(), new AbortController(), new AbortController().signal, new ReadableStream()].map(x => [Object.keys(x), JSON.stringify(x)]);
//# accessors are enumerable on the prototype
return [URL, TextEncoder, TextDecoder, Blob, AbortController, FormData].map(C => { const o = []; for (const k in C.prototype) o.push(k); return o.sort(); });
//# class constructors are not enumerable globals
return ['URL', 'Blob', 'Event', 'TextEncoder', 'CryptoKey', 'ReadableStream', 'Buffer'].map(n => Object.prototype.propertyIsEnumerable.call(globalThis, n));
//# classes need new
return Promise.all([URL, URLSearchParams, TextEncoder, TextDecoder, Blob, File, FormData, Event, EventTarget, AbortController, ReadableStream, WritableStream, TransformStream].map(C => fail(() => C('http://a'))));
//# accessors reject foreign receivers
return Promise.all([[URLSearchParams, 'size'], [Blob, 'size'], [TextDecoder, 'encoding'], [AbortController, 'signal'], [AbortSignal, 'aborted'], [CryptoKey, 'type']].map(([C, k]) => fail(() => Object.getOwnPropertyDescriptor(C.prototype, k).get.call({}))));
//# prototype chains
return [Object.getPrototypeOf(File) === Blob, Object.getPrototypeOf(CustomEvent) === Event, Object.getPrototypeOf(AbortSignal) === EventTarget, new AbortController().signal instanceof EventTarget];
//# option arguments must be objects
return [await fail(() => new Event('a', 5)), new Event('a', null).bubbles, await fail(() => new CustomEvent('a', 'x')), await fail(() => new TextDecoder('utf-8', 5)), new TextDecoder('utf-8', null).fatal, await fail(() => new TextDecoder().decode(new Uint8Array(1), 5))];
//# method lengths
return [URLSearchParams.prototype.forEach.length, FormData.prototype.forEach.length, TextDecoder.prototype.decode.length];
