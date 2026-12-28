//// csv_buffer
const parse = require('csv-parse/lib/sync');
console.log(parse(Buffer.from('a,b\n1,2'), { columns: true }));

//// buffer_uses
//: why: "The reference console turns a Buffer into a plain byte array; s1post keeps the name Buffer"
//: ours: {"console":[["log","eGluIGNow6Bv","xin chào","hi","ab",2,true],["log",{"type":"Buffer","data":[1,2]},"{\"type\":\"Buffer\",\"data\":[104,105]}",true]]}
console.log(Buffer.from('xin chào').toString('base64'), Buffer.from('eGluIGNow6Bv', 'base64').toString('utf8'), Buffer.from('6869', 'hex').toString(), Buffer.concat([Buffer.from('a'), Buffer.from('b')]).toString(), Buffer.byteLength('đ'), Buffer.isBuffer(Buffer.alloc(2)));
pm.environment.set('basic', 'Basic ' + Buffer.from('user:mật khẩu').toString('base64')); console.log(Buffer.from([1, 2]), JSON.stringify(Buffer.from('hi')), require('buffer').Buffer === Buffer);

//// response_stream_buffer
//: reply: {"status":200,"headers":[["Content-Type","image/png"]],"bodyBase64":"iVBORw0KGgo="}
console.log(pm.response.stream.toString('hex'), Buffer.isBuffer(pm.response.stream), pm.response.stream.length, pm.response.stream.slice(0, 4).toString('latin1'), pm.response.responseSize);
console.log(CryptoJS.lib.WordArray.create(pm.response.stream).sigBytes);

//// response_stream_libs
//: reply: {"status":200,"headers":[["Content-Type","text/csv"]],"body":"a,b\n1,2"}
const parse = require('csv-parse/lib/sync'); console.log(parse(pm.response.stream, { columns: true }));
console.log(CryptoJS.SHA256(CryptoJS.lib.WordArray.create(pm.response.stream)).toString().length);

//// url_class
const u = new URL('https://a.vn:8080/x/y?b=2&a=1#h'); u.searchParams.append('tên', 'giá trị'); u.searchParams.sort();
console.log(u.href, u.host, u.pathname, u.searchParams.get('a'), [...u.searchParams], new URLSearchParams({ a: 1, b: 'x y' }).toString(), u.toString() === String(u));

//// send_request_url_object
//: phase: "prerequest"
//: replies: {"/f":{"status":200,"body":"ok"}}
const r = await pm.sendRequest({ url: new URL('__BASE__/f?a=1').toString(), method: 'POST', body: { mode: 'raw', raw: new URLSearchParams({ a: 1 }).toString() } }); console.log(r.code);
const { Request } = require('postman-collection');
console.log((await pm.sendRequest(new Request({ url: '__BASE__/f', method: 'DELETE' }))).code);

//// node_modules_all
for (const n of ['path', 'assert', 'buffer', 'util', 'url', 'punycode', 'querystring', 'string_decoder', 'stream', 'timers', 'events']) console.log(n, typeof require(n));
const assert = require('assert'); try { assert.strictEqual(1, 2); } catch (e) { console.log(e.name, e.code); }
console.log(require('path').join('/a', '../b'), require('util').inspect({ a: 1 }), require('querystring').stringify({ a: [1, 2], b: 'x y' }), require('url').parse('http://a.b/c?d=1').pathname);
const EE = require('events'); const e = new EE(); e.on('x', v => console.log('ev', v)); e.emit('x', 1);

//// text_encoder_hash
const h = await crypto.subtle.digest('SHA-256', new TextEncoder().encode('đây')); console.log(Array.from(new Uint8Array(h)).map(b => b.toString(16).padStart(2, '0')).join(''));
console.log(typeof crypto.randomUUID(), crypto.getRandomValues(new Uint8Array(4)).length, CryptoJS.SHA256('đây').toString());

//// subtle_hmac_vs_cryptojs
const enc = new TextEncoder(); const key = await crypto.subtle.importKey('raw', enc.encode('k'), { name: 'HMAC', hash: 'SHA-256' }, false, ['sign']);
const sig = await crypto.subtle.sign('HMAC', key, enc.encode('dữ liệu')); const b64 = btoa(String.fromCharCode(...new Uint8Array(sig)));
console.log(b64, b64 === CryptoJS.HmacSHA256('dữ liệu', 'k').toString(CryptoJS.enc.Base64));
pm.test('ký', async () => { const k = await crypto.subtle.verify('HMAC', key, sig, enc.encode('x')).catch(e => e.name); pm.expect(k).to.equal('InvalidAccessError'); });

//// structured_clone_and_abort
const a = { d: new Date(0), m: new Map([[1, 2]]) }; const b = structuredClone(a); console.log(b, b.d !== a.d);
const ac = new AbortController(); ac.signal.addEventListener('abort', () => console.log('hủy', ac.signal.reason.name)); ac.abort(); console.log(ac.signal.aborted);

//// url_object
const u = new URL('http://127.0.0.1:4242/x?a=1#h');
await new Promise((done) => pm.sendRequest(u.href, done));
await new Promise((done) => pm.sendRequest(u.toString(), done));

//// abort_long
const t = Date.now(); AbortSignal.timeout(4000); setTimeout(() => console.log('x'), 1);
