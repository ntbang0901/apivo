//# Blob joins every kind of part
const b = new Blob(['é', unhex('0102'), unhex('030405').buffer, new DataView(unhex('0a0b0c').buffer, 1, 1), new Blob(['z']), 5]); return [b.size, hex(await b.arrayBuffer())];
//# Blob type is lowercased and checked
return [new Blob([], { type: 'Text/HTML' }).type, new Blob([], { type: 'té' }).type, new Blob([]).type, new Blob([], { type: undefined }).type];
//# Blob text decodes UTF-8 with replacement and keeps the BOM rule
return [codes(await new Blob([unhex('ff61')]).text()), codes(await new Blob([unhex('efbbbf61')]).text())];
//# Blob slice
const b = new Blob(['0123456789'], { type: 'a/b' }); return Promise.all([b.slice(2, 5), b.slice(-3), b.slice(4, 2), b.slice(0, -8), b.slice(3, 99), b.slice(NaN, 1)].map(async s => [await s.text(), s.type, s.size]));
//# Blob slice content type
return new Blob(['x']).slice(0, 1, 'X/Y').type;
//# Blob bytes
const u = await new Blob(['abc']).bytes(); return [hex(u), u.constructor.name];
//# Blob copies its input
const u = unhex('6162'); const b = new Blob([u]); u[0] = 0; const c = new Uint8Array(await b.arrayBuffer()); c[1] = 0; return b.text();
//# Blob rejects bad parts
return [await fail(() => new Blob('abc')), await fail(() => new Blob(5)), await fail(() => new Blob([Symbol('x')])), await fail(() => new Blob(null))];
//# Blob accepts any iterable
return new Blob(new Set(['a', 'b'])).text();
//# Blob stream yields bytes
const r = new Blob(['hello']).stream().getReader(); const one = await r.read(); const two = await r.read(); return [hex(one.value), one.done, two.done];
//# Blob stream of a large blob keeps every byte
let n = 0; for await (const c of new Blob([new Uint8Array(200000)]).stream()) n += c.length; return n;
//# File name and lastModified
//! The File API standard declares lastModified as long long, so the fraction is dropped; Node keeps 12.9.
//= ["x/y.txt", 2, "text/plain", 12, "ab", true]
const f = new File(['ab'], 'x/y.txt', { type: 'text/plain', lastModified: 12.9 }); return [f.name, f.size, f.type, f.lastModified, await f.text(), f instanceof Blob];
//# File lastModified defaults to now
const t = Date.now(); const f = new File([], 'a'); return f.lastModified >= t && f.lastModified <= Date.now();
//# File needs two arguments
return [await fail(() => new File(['a'])), await fail(() => new File())];
//# File slice is a Blob
const s = new File(['abc'], 'n').slice(1); return [s.constructor.name, await s.text(), 'name' in s];
//# FormData append set get
const f = new FormData(); f.append('a', 1); f.append('a', '2'); f.append('b', null); f.set('a', 'x'); f.append('a', 'y'); return [f.get('a'), f.getAll('a'), f.get('b'), f.get('z'), f.getAll('z'), f.has('a'), f.has('z')];
//# FormData turns a Blob into a File
const f = new FormData(); f.append('b', new Blob(['q'], { type: 't/x' })); f.append('n', new Blob(['q']), 'n.txt'); f.append('f', new File(['w'], 'w.txt')); f.append('g', new File(['w'], 'w.txt'), 'g.txt'); return ['b', 'n', 'f', 'g'].map(k => { const v = f.get(k); return [v.constructor.name, v.name, v.type, v.size]; });
//# FormData keeps order
const f = new FormData(); f.append('a', 1); f.append('b', 2); f.append('a', 3); f.set('a', 9); f.delete('b'); f.append('c', 4); return [[...f], [...f.keys()], [...f.values()]];
//# FormData argument errors
const f = new FormData(); return [await fail(() => f.append('a')), await fail(() => f.append('a', 'b', 'c')), await fail(() => new FormData({})), await fail(() => FormData())];
//# FormData forEach and iterator tag
const f = new FormData(); f.append('a', 1); const o = []; f.forEach((v, k, s) => o.push(v, k, s === f)); return [o, Object.prototype.toString.call(f.entries())];
//# Blob slice rounds and clamps its bounds
const b = new Blob(['hello!']); return [b.slice(1.7).size, b.slice(0.5).size, b.slice(1.5).size, b.slice(-1.7).size, b.slice(Infinity).size, b.slice(0, -Infinity).size, b.slice(NaN, '3').size, b.slice(null, 2).size];
