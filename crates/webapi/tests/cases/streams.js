//# ReadableStream default reader
const s = new ReadableStream({ start(c) { c.enqueue('a'); c.enqueue('b'); c.close(); } }); const r = s.getReader(); return [s.locked, await r.read(), await r.read(), await r.read(), await r.closed];
//# ReadableStream async iteration
const s = new ReadableStream({ n: 0, pull(c) { if (this.n === 3) c.close(); else c.enqueue(this.n++); } }); const o = []; for await (const x of s) o.push(x); return [o, s.locked];
//# ReadableStream error reaches the reader
const s = new ReadableStream({ start(c) { c.error(new RangeError('x')); } }); return fail(() => s.getReader().read());
//# ReadableStream cancel passes the reason
let why; const s = new ReadableStream({ cancel(r) { why = r; } }); await s.cancel('stop'); return [why, await s.getReader().read()];
//# ReadableStream cannot be locked twice
const s = new ReadableStream(); s.getReader(); return [await fail(() => s.getReader()), await fail(() => s.cancel())];
//# ReadableStream tee
const [a, b] = new ReadableStream({ start(c) { c.enqueue(1); c.enqueue(2); c.close(); } }).tee(); return [await collect(a), await collect(b)];
//# ReadableStream backpressure with strategies
let pulls = 0; const s = new ReadableStream({ pull(c) { pulls++; c.enqueue('abc'); } }, { highWaterMark: 7, size: x => x.length }); await new Promise(r => setTimeout(r, 1)); return pulls;
//# ReadableStream BYOB reader fills the given view
const s = new ReadableStream({ type: 'bytes', start(c) { c.enqueue(unhex('0102030405')); c.close(); } }); const r = s.getReader({ mode: 'byob' }); const one = await r.read(new Uint8Array(3)); const two = await r.read(new Uint8Array(9)); return [hex(one.value), hex(two.value), r.constructor.name];
//# ReadableStream byobRequest
const s = new ReadableStream({ type: 'bytes', pull(c) { const v = c.byobRequest.view; v[0] = 9; c.byobRequest.respond(1); } }); const r = await s.getReader({ mode: 'byob' }).read(new Uint8Array(4)); return [hex(r.value), r.done];
//# ReadableStream.from
return collect(ReadableStream.from(['a', 'b']));
//# WritableStream receives chunks in order
const o = []; const w = new WritableStream({ write(c) { o.push(c); }, close() { o.push('end'); } }).getWriter(); w.write(1); w.write(2); await w.close(); return o;
//# WritableStream abort and error
let why; const s = new WritableStream({ abort(r) { why = r; } }); await s.abort('x'); const w = new WritableStream({ write() { throw new RangeError('q'); } }).getWriter(); return [why, await fail(() => w.write(1)), await fail(() => w.closed)];
//# WritableStream desiredSize
const w = new WritableStream({ write() { return new Promise(() => {}); } }, new CountQueuingStrategy({ highWaterMark: 2 })).getWriter(); const a = w.desiredSize; w.write(1); w.write(2); return [a, w.desiredSize];
//# TransformStream maps and flushes
const t = new TransformStream({ transform(x, c) { c.enqueue(x * 2); }, flush(c) { c.enqueue('end'); } }); return collect(ReadableStream.from([1, 2]).pipeThrough(t));
//# pipeTo copies and closes
const o = []; await ReadableStream.from([1, 2]).pipeTo(new WritableStream({ write(x) { o.push(x); }, close() { o.push('c'); } })); return o;
//# pipeTo stops on an abort signal
const c = new AbortController(); const p = new ReadableStream().pipeTo(new WritableStream(), { signal: c.signal }); c.abort(); return fail(() => p);
//# queuing strategies
const b = new ByteLengthQueuingStrategy({ highWaterMark: 4 }); return [b.highWaterMark, b.size(unhex('0102')), new CountQueuingStrategy({ highWaterMark: 1 }).size('zzz'), await fail(() => new CountQueuingStrategy())];
//# TextEncoderStream joins surrogate pairs across chunks
const t = new TextEncoderStream(); const o = await collect(ReadableStream.from(['a\ud83d', '\ude00b', '', 'c\ud800']).pipeThrough(t)); return [t.encoding, hex(join(o))];
//# TextDecoderStream joins bytes across chunks
const t = new TextDecoderStream(); const o = await collect(ReadableStream.from([unhex('61e2'), unhex('82ac'), unhex('f0')]).pipeThrough(t)); return [t.encoding, t.fatal, t.ignoreBOM, codes(o.join(''))];
//# TextDecoderStream fatal errors the stream
return fail(() => collect(ReadableStream.from([unhex('ff')]).pipeThrough(new TextDecoderStream('utf-8', { fatal: true }))));
//# compression round trip in every format
const src = 'xin chào '.repeat(5000); const out = []; for (const f of ['gzip', 'deflate', 'deflate-raw']) { const z = join(await collect(new Blob([src]).stream().pipeThrough(new CompressionStream(f)))); const back = join(await collect(new Blob([z]).stream().pipeThrough(new DecompressionStream(f)))); out.push([f, z.length < 2000, new TextDecoder().decode(back) === src]); } return out;
//# gzip output starts with the gzip magic
const z = join(await collect(new Blob(['a']).stream().pipeThrough(new CompressionStream('gzip')))); return hex(z.subarray(0, 3));
//# DecompressionStream reads data made by zlib
const f = async (fmt, h) => new TextDecoder().decode(join(await collect(new Blob([unhex(h)]).stream().pipeThrough(new DecompressionStream(fmt))))); return [await f('gzip', '1f8b0800000000000013cb48cdc9c907008 6a6103605000000'.replace(' ', '')), await f('deflate', '789ccb48cdc9c907000 62c0215'.replace(' ', '')), await f('deflate-raw', 'cb48cdc9c90700')];
//# DecompressionStream rejects damaged, truncated and trailing data
const f = (fmt, h) => fail(() => collect(new Blob([unhex(h)]).stream().pipeThrough(new DecompressionStream(fmt)))); return [await f('gzip', '00112233'), await f('gzip', '1f8b0800000000000013cb48cd'), await f('deflate', '789ccb48cdc9c90700062c0216'), await f('deflate', '789ccb48cdc9c90700062c021500'), await f('deflate-raw', '')].map(x => x.split(' ')[0]);
//# compression rejects unknown formats and chunks that are not bytes
//! The Compression standard only takes a BufferSource; Node also takes a string.
//= ["TypeError", "TypeError", "TypeError"]
return [await fail(() => new CompressionStream('zip')), await fail(() => new DecompressionStream()), await fail(() => collect(ReadableStream.from(['text']).pipeThrough(new CompressionStream('gzip'))))];
//# DecompressionStream checks the gzip checksum and length
const f = tail => fail(() => collect(new Blob([unhex('1f8b0800000000000013cb48cdc9c90700' + tail)]).stream().pipeThrough(new DecompressionStream('gzip')))); return [await f('86a6103605000000'), await f('87a6103605000000'), await f('86a6103606000000')].map(x => x.split(' ')[0]);
