//# TextEncoder encodes every UTF-8 length
return hex(new TextEncoder().encode('aé€😀'));
//# TextEncoder replaces lone surrogates
return hex(new TextEncoder().encode('a\ud800b\udc00'));
//# TextEncoder default input
return [hex(new TextEncoder().encode()), hex(new TextEncoder().encode(undefined)), hex(new TextEncoder().encode(null)), new TextEncoder().encoding];
//# TextEncoder keeps NUL
return hex(new TextEncoder().encode('a\0b'));
//# TextEncoder encodeInto stops before a character that does not fit
const b = new Uint8Array(5); const r = new TextEncoder().encodeInto('aé😀z', b); return [r.read, r.written, hex(b)];
//# TextEncoder encodeInto counts UTF-16 units read
const b = new Uint8Array(20); const r = new TextEncoder().encodeInto('😀é\ud800', b); return [r.read, r.written, hex(b)];
//# TextEncoder encodeInto rejects other views
return fail(() => new TextEncoder().encodeInto('a', new Uint16Array(3)));
//# TextDecoder decodes UTF-8
return new TextDecoder().decode(unhex('61c3a9e282acf09f9880'));
//# TextDecoder replaces malformed bytes one maximal subpart at a time
return codes(new TextDecoder().decode(unhex('f08080fe61e282')));
//# TextDecoder fatal throws TypeError
return fail(() => new TextDecoder('utf-8', { fatal: true }).decode(unhex('c328')));
//# TextDecoder fatal accepts valid input after a failure
const d = new TextDecoder('utf-8', { fatal: true }); const e = await fail(() => d.decode(unhex('ff'))); return [e, d.decode(unhex('6162'))];
//# TextDecoder removes one BOM
return codes(new TextDecoder().decode(unhex('efbbbfefbbbf61')));
//# TextDecoder ignoreBOM keeps the BOM
return codes(new TextDecoder('utf-8', { ignoreBOM: true }).decode(unhex('efbbbf61')));
//# TextDecoder stream joins a split character
const d = new TextDecoder(); return [d.decode(unhex('e282'), { stream: true }), d.decode(unhex('ac61'), { stream: true }), codes(d.decode(unhex('f09f'), { stream: true })), codes(d.decode())];
//# TextDecoder stream handles a split BOM
const d = new TextDecoder(); return [codes(d.decode(unhex('efbb'), { stream: true })), codes(d.decode(unhex('bf61'), { stream: true })), codes(d.decode()), codes(d.decode(unhex('efbbbf62')))];
//# TextDecoder UTF-16LE and BE
return [new TextDecoder('utf-16le').decode(unhex('6100ac203dd800de')), new TextDecoder('utf-16be').decode(unhex('006120acd83dde00')), new TextDecoder('utf-16').encoding];
//# TextDecoder UTF-16LE odd byte and lone surrogate
return [codes(new TextDecoder('utf-16le').decode(unhex('610062'))), codes(new TextDecoder('utf-16le').decode(unhex('00d86100')))];
//# TextDecoder latin1 is windows-1252
const d = new TextDecoder('latin1'); return [d.encoding, codes(d.decode(unhex('80e9ff9f')))];
//# TextDecoder labels are trimmed and case-insensitive
return ['UTF8', ' utf-8\n', 'ascii', 'ISO-8859-1', 'unicode-1-1-utf-8', 'utf-16BE', 'windows-1258', 'Shift_JIS', 'euc-kr', 'gbk'].map(l => new TextDecoder(l).encoding);
//# TextDecoder unknown label throws RangeError
return [await fail(() => new TextDecoder('nope')), await fail(() => new TextDecoder('replacement')), await fail(() => new TextDecoder(''))];
//# TextDecoder legacy encodings
return [new TextDecoder('shift_jis').decode(unhex('82a0')), new TextDecoder('windows-1258').decode(unhex('d0fe')), new TextDecoder('gbk').decode(unhex('c4e3')), new TextDecoder('koi8-r').decode(unhex('c1'))];
//# TextDecoder accepts ArrayBuffer, DataView and offset views
const u = unhex('0061620063'); return [new TextDecoder().decode(u.buffer).length, new TextDecoder().decode(new DataView(u.buffer, 1, 2)), new TextDecoder().decode(u.subarray(1, 3)), new TextDecoder().decode(new Uint16Array(unhex('61626364').buffer))];
//# TextDecoder rejects strings
return [await fail(() => new TextDecoder().decode('abc')), await fail(() => new TextDecoder().decode({}))];
//# TextDecoder attributes
const d = new TextDecoder('utf-8', { fatal: 1 }); return [d.encoding, d.fatal, d.ignoreBOM, Object.keys(d)];
//# btoa
return [btoa(''), btoa('a'), btoa('ab'), btoa('abc'), btoa('\xff\x00é'), btoa(12), btoa(null)];
//# btoa rejects characters above U+00FF
return fail(() => btoa('đ'));
//# atob forgiving decode
return [atob(''), atob('YQ=='), atob('YQ'), atob(' Y\tW\nJ\fj\r '), codes(atob('/+8='))];
//# atob rejects malformed input
return Promise.all(['a', 'YQ=', 'YQ===', '=', 'Y-Q_', 'YW\u00a0Jj', 'YWJjZ'].map(s => fail(() => atob(s))));
//# atob accepts non-zero trailing bits
return [atob('YR=='), atob('YWK=')];
//# atob converts its argument
return [codes(atob(null)), codes(atob(1234))];
