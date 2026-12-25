//# digest of abc matches FIPS 180-4
const d = async a => hex(await crypto.subtle.digest(a, utf8('abc'))); return [
is(await d('SHA-1'), 'a9993e364706816aba3e25717850c26c9cd0d89d'),
is(await d('SHA-256'), 'ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad'),
is(await d('SHA-384'), 'cb00753f45a35e8bb5a03d699ac65007272c32ab0eded1631a8b605a43ff5bed8086072ba1e7cc2358baeca134c825a7'),
is(await d('SHA-512'), 'ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f')];
//# digest of empty input and object algorithm
return [is(hex(await crypto.subtle.digest({ name: 'sha-256' }, new ArrayBuffer(0))), 'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855'), (await crypto.subtle.digest('SHA-1', new Uint8Array())) instanceof ArrayBuffer];
//# digest of a long FIPS message
return is(hex(await crypto.subtle.digest('SHA-256', utf8('abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq'))), '248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1');
//# digest reads only the bytes of the view
const u = utf8('xabcx'); return hex(await crypto.subtle.digest('SHA-1', u.subarray(1, 4)));
//# digest errors
return [await fail(() => crypto.subtle.digest('MD5', new Uint8Array())), await fail(() => crypto.subtle.digest('SHA-256', 'abc')), await fail(() => crypto.subtle.digest({}, new Uint8Array())), await fail(() => crypto.subtle.digest('SHA-256'))];
//# getRandomValues fills and returns the same array
const a = new Uint8Array(64); const r = crypto.getRandomValues(a); const w = crypto.getRandomValues(new Uint32Array(8)); const big = new Uint8Array(10); crypto.getRandomValues(big.subarray(2, 8)); return [r === a, a.some(x => x), w.some(x => x > 0xffffff), big[0] + big[1] + big[8] + big[9]];
//# getRandomValues errors
return [await fail(() => crypto.getRandomValues(new Uint8Array(65537))), await fail(() => crypto.getRandomValues(new Float32Array(1))), await fail(() => crypto.getRandomValues([1])), await fail(() => crypto.getRandomValues(new DataView(new ArrayBuffer(2)))), crypto.getRandomValues(new Uint8Array(65536)).length];
//# randomUUID is version 4
const u = crypto.randomUUID(); return [/^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/.test(u), u !== crypto.randomUUID()];
//# crypto classes cannot be constructed
return [await fail(() => new Crypto()), await fail(() => new SubtleCrypto()), await fail(() => new CryptoKey()), crypto instanceof Crypto, crypto.subtle instanceof SubtleCrypto, crypto.subtle === crypto.subtle];
//# HMAC matches RFC 4231 case 1
const k = await crypto.subtle.importKey('raw', new Uint8Array(20).fill(0x0b), { name: 'HMAC', hash: 'SHA-256' }, false, ['sign']); return is(hex(await crypto.subtle.sign('HMAC', k, utf8('Hi There'))), 'b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7');
//# HMAC matches RFC 4231 case 2 for SHA-512
const k = await crypto.subtle.importKey('raw', utf8('Jefe'), { name: 'HMAC', hash: 'SHA-512' }, false, ['sign']); return is(hex(await crypto.subtle.sign('HMAC', k, utf8('what do ya want for nothing?'))), '164b7a7bfcf819e2e395fbe73b56e0a387bd64222e831fd610270cd7ea2505549758bf75c05a994a6d034f65f8f0e6fdcaeab1a34d4a6b4b636e070a38bce737');
//# HMAC matches RFC 4231 case 6 with a long key
const k = await crypto.subtle.importKey('raw', new Uint8Array(131).fill(0xaa), { name: 'HMAC', hash: 'SHA-256' }, false, ['sign']); return is(hex(await crypto.subtle.sign('HMAC', k, utf8('Test Using Larger Than Block-Size Key - Hash Key First'))), '60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54');
//# HMAC matches RFC 2202 for SHA-1
const k = await crypto.subtle.importKey('raw', utf8('Jefe'), { name: 'hmac', hash: { name: 'sha-1' } }, false, ['sign']); return [is(hex(await crypto.subtle.sign('HMAC', k, utf8('what do ya want for nothing?'))), 'effcdf6ae5eb2fa2d27416d5f184df9c259a7c79'), k.algorithm];
//# HMAC verify
const k = await crypto.subtle.importKey('raw', utf8('k'), { name: 'HMAC', hash: 'SHA-256' }, true, ['sign', 'verify']); const s = new Uint8Array(await crypto.subtle.sign('HMAC', k, utf8('m'))); const good = await crypto.subtle.verify('HMAC', k, s, utf8('m')); s[0] ^= 1; return [good, await crypto.subtle.verify('HMAC', k, s, utf8('m')), await crypto.subtle.verify('HMAC', k, s.subarray(0, 5), utf8('m'))];
//# HMAC key properties
const k = await crypto.subtle.importKey('raw', utf8('key'), { name: 'HMAC', hash: 'SHA-384' }, true, ['verify', 'sign']); return [k.type, k.extractable, k.algorithm, k.usages, Object.prototype.toString.call(k), Object.keys(k), k.usages === k.usages, k.algorithm === k.algorithm];
//# HMAC generateKey length defaults to the block size
const g = async (h, length) => { const k = await crypto.subtle.generateKey({ name: 'HMAC', hash: h, ...(length && { length }) }, true, ['sign']); return [k.algorithm, (await crypto.subtle.exportKey('raw', k)).byteLength]; }; return [await g('SHA-1'), await g('SHA-256'), await g('SHA-512'), await g('SHA-256', 128)];
//# HMAC JWK round trip
const jwk = { kty: 'oct', k: 'c2VjcmV0', alg: 'HS256', key_ops: ['sign'], ext: true }; const k = await crypto.subtle.importKey('jwk', jwk, { name: 'HMAC', hash: 'SHA-256' }, true, ['sign']); return [await crypto.subtle.exportKey('jwk', k), hex(await crypto.subtle.exportKey('raw', k))];
//# HMAC import errors
const i = (f, d, a, u = ['sign'], x = true) => fail(() => crypto.subtle.importKey(f, d, a, x, u)); const H = { name: 'HMAC', hash: 'SHA-256' }; return [await i('raw', new Uint8Array(), H), await i('raw', utf8('k'), H, []), await i('raw', utf8('k'), H, ['encrypt']), await i('raw', utf8('k'), { name: 'HMAC' }), await i('raw', utf8('k'), { name: 'HMAC', hash: 'MD5' }), await i('jwk', { kty: 'RSA', k: 'YQ' }, H), await i('jwk', { kty: 'oct', k: 'YQ', alg: 'HS512' }, H), await i('jwk', { kty: 'oct', k: 'YQ', ext: false }, H), await i('jwk', { kty: 'oct', k: 'YQ', key_ops: ['verify'] }, H), await i('spki', utf8('k'), H), await i('bogus', utf8('k'), H), await i('raw', utf8('k'), H, ['bogus'])];
//# keys refuse work they were not made for
const k = await crypto.subtle.importKey('raw', utf8('k'), { name: 'HMAC', hash: 'SHA-256' }, false, ['verify']); return [await fail(() => crypto.subtle.sign('HMAC', k, utf8('m'))), await fail(() => crypto.subtle.exportKey('raw', k)), await fail(() => crypto.subtle.sign('ECDSA', k, utf8('m'))), await fail(() => crypto.subtle.sign('HMAC', {}, utf8('m'))), await fail(() => crypto.subtle.encrypt('HMAC', k, utf8('m')))];
//# subtle calls return promises even for bad arguments
const p = crypto.subtle.digest(); const isP = p instanceof Promise; p.catch(() => {}); return isP;
//# input is copied before the promise settles
const u = utf8('abc'); const p = crypto.subtle.digest('SHA-1', u); u.fill(0); return is(hex(await p), 'a9993e364706816aba3e25717850c26c9cd0d89d');
//# HMAC verify needs the whole signature
const k = await crypto.subtle.importKey('raw', utf8('k'), { name: 'HMAC', hash: 'SHA-256' }, true, ['sign', 'verify']); const s = new Uint8Array(await crypto.subtle.sign('HMAC', k, utf8('m'))); const longer = new Uint8Array(33); longer.set(s); const v = x => crypto.subtle.verify('HMAC', k, x, utf8('m')); return [await v(s), await v(s.subarray(0, 5)), await v(new Uint8Array()), await v(longer)];
