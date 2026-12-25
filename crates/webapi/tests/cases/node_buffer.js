//# Buffer.from every encoding
return ['utf8', 'hex', 'base64', 'base64url', 'latin1', 'ascii', 'binary', 'ucs2', 'utf16le'].map(e => hex(Buffer.from('616ä=', e)));
//# Buffer base64url
const b = Buffer.from('fbff61', 'hex'); return [b.toString('base64url'), Buffer.from('ab').toString('base64url'), hex(Buffer.from('-_9h', 'base64url')), Buffer.isEncoding('base64url'), Buffer.byteLength('-_9h', 'base64url'), JSON.parse(Buffer.from('eyJhIjoxfQ', 'base64url').toString()), b.toString('BASE64URL')];
//# Buffer hex stops at the first bad pair
return ['616', '6g61', '61 62', 'zz', '6162zz63'].map(s => hex(Buffer.from(s, 'hex')));
//# Buffer toString every encoding
const b = Buffer.from('fffe61c3a9', 'hex'); return ['hex', 'base64', 'latin1', 'ascii', 'utf16le', 'utf8'].map(e => codes(b.toString(e)));
//# Buffer base64 input is lenient
return ['YQ', 'YQ==', 'Y Q\n==', 'a-_/', '====', 'YW=Jj'].map(s => hex(Buffer.from(s, 'base64')));
//# Buffer from arrays, buffers and views
const u = unhex('0102ff'); const shared = Buffer.from(u.buffer); const copy = Buffer.from(u); u[0] = 9; return [hex(shared), hex(copy), hex(Buffer.from([1, 256, -1])), hex(Buffer.from(u.buffer, 1, 1)), hex(Buffer.from({ type: 'Buffer', data: [7] }))];
//# Buffer.from rejects numbers and null
return [await fail(() => Buffer.from(5)), await fail(() => Buffer.from(null)), await fail(() => Buffer.from('a', 'nope'))];
//# Buffer alloc fill concat compare equals
return [hex(Buffer.alloc(3)), hex(Buffer.alloc(5, 'ab')), hex(Buffer.concat([Buffer.from('a'), Buffer.from('b')])), hex(Buffer.concat([Buffer.from('abc')], 2)), Buffer.compare(Buffer.from('a'), Buffer.from('b')), Buffer.from('a').equals(Buffer.from('a'))];
//# Buffer is a Uint8Array
const b = Buffer.from('ab'); return [b instanceof Uint8Array, Buffer.isBuffer(b), Buffer.isBuffer(new Uint8Array(1)), Object.prototype.toString.call(b), b.length, b.slice(1) instanceof Buffer, b.constructor === Buffer];
//# Buffer numbers
const b = Buffer.alloc(24); b.writeUInt32BE(0xdeadbeef, 0); b.writeInt16LE(-2, 4); b.writeDoubleBE(1.5, 6); b.writeUInt8(255, 14); b.writeBigInt64LE(-5n, 15); return [hex(b), b.readUInt32LE(0), b.readInt16LE(4), b.readDoubleBE(6), b.readInt8(14), b.readBigInt64LE(15), b.readUIntBE(0, 3), await fail(() => b.readUInt32LE(22))];
//# Buffer search and slices
const b = Buffer.from('hello world'); return [b.indexOf('o'), b.lastIndexOf('o'), b.includes('wor'), b.indexOf(Buffer.from('ld')), b.subarray(0, 5).toString(), b.slice(-5).toString(), b.indexOf('zz')];
//# Buffer toJSON and JSON
return JSON.stringify(Buffer.from('ab'));
//# Buffer byteLength isEncoding and swap
return [Buffer.byteLength('é😀'), Buffer.byteLength('YWJj', 'base64'), Buffer.isEncoding('UTF-8'), Buffer.isEncoding('x'), hex(Buffer.from('0102', 'hex').swap16())];
//# Buffer write returns the byte count
const b = Buffer.alloc(4); return [b.write('é€'), hex(b), b.write('zz', 3), hex(b), b.write('ff', 0, 'hex'), hex(b)];
//# Buffer view of a slice shares memory
const b = Buffer.from('abc'); b.slice(1, 2)[0] = 120; return b.toString();
//# buffer module exports
const m = require('buffer'); return [m.Buffer === Buffer, m.Blob === Blob, m.File === File, typeof m.atob, typeof m.btoa, typeof m.kMaxLength, typeof m.constants.MAX_LENGTH];
//# atob and Buffer agree
return Buffer.from(atob('/+8='), 'latin1').toString('hex');
//# Buffer works with TextDecoder, Blob and digest
const b = Buffer.from('xabc').slice(1); return [new TextDecoder().decode(b), await new Blob([b]).text(), hex(await crypto.subtle.digest('SHA-1', b))];
//# Buffer equals accepts any Uint8Array
const b = Buffer.from('abc'); return [b.equals(new Uint8Array([97, 98, 99])), b.equals(new Uint8Array([97])), b.equals(b), await fail(() => b.equals('abc'))];
