//# URL splits every component
return parts(new URL('https://us%20er:p%40ss@Example.COM:8443/a/../b/./c%20d?q=1&r=a b#frag ment'));
//# URL drops the default port
return ['http://a:80/', 'https://a:443/', 'ws://a:80', 'wss://a:443', 'ftp://a:21/', 'http://a:443/'].map(u => new URL(u).href);
//# URL resolves against a base
return ['../x', '//h2/y', '?q', '#f', '/abs', 'http:z', ''].map(u => new URL(u, 'http://h/a/b/c?k#j').href);
//# URL accepts a URL object as base
return new URL('d', new URL('http://h/a/b')).href;
//# URL invalid input throws TypeError with a code
try { new URL('nope'); } catch (e) { return [e.name, e.code, e.message, e.input, e instanceof TypeError]; }
//# URL invalid inputs
return Promise.all(['', '//x', 'http://', 'http://a b/', 'http://a:99999/', 'http://[::1', 'http://1.2.3.256/', 'http://a%00b/'].map(u => fail(() => new URL(u))));
//# URL without arguments
return [await fail(() => new URL()), await fail(() => URL('http://a')), await fail(() => URL.canParse())];
//# URL canParse and parse
return [URL.canParse('http://a'), URL.canParse('a'), URL.canParse('a', 'http://b'), URL.parse('a'), URL.parse('a', 'http://b').href];
//# URL normalizes IPv4 and IPv6 hosts
return ['http://0x7f.1/', 'http://2130706433/', 'http://[2001:db8:0:0:0:0:0:1]/', 'http://[::ffff:1.2.3.4]/'].map(u => new URL(u).host);
//# URL converts international hosts to punycode
return [new URL('http://münchen.de/ä?ö#ü').href, new URL('http://xn--mnchen-3ya.de/').hostname, new URL('http://ＧＯ.com/').hostname];
//# URL origin
return ['http://u:p@a:81/x', 'https://a', 'file:///x', 'data:text/plain,hi', 'blob:https://a.com/id', 'custom://h/x'].map(u => new URL(u).origin);
//# URL encodes each part with its own set
return new URL("http://h/a\"<>`{}|^'?a\"<>`{}|^'#a\"<>`{}|^'").href;
//# URL strips whitespace and tabs
return new URL('  ht\ntp://a/\tb c \n').href;
//# URL opaque path
return parts(new URL('mailto:a@b.c?subject=x y'));
//# URL backslashes in special schemes
return [new URL('http:\\\\h\\a\\b').href, new URL('custom://h/a\\b').href];
//# URL setters change href
const u = new URL('http://a/b'); u.protocol = 'https'; u.username = 'ü:'; u.password = 'p@'; u.host = 'c.d:81'; u.pathname = 'x y'; u.search = 'k=v w'; u.hash = 'h i'; return parts(u);
//# URL port setter
const u = new URL('http://a:81/'); const out = []; for (const p of ['82', '80', '99999', '8a', 'x', '']) { u.port = p; out.push(u.port); } return out;
//# URL hostname setter ignores a port and rejects bad hosts
const u = new URL('http://a:81/'); u.hostname = 'b:90'; const one = u.host; u.hostname = 'c'; const two = u.host; u.hostname = 'x y'; u.hostname = ''; return [one, two, u.host];
//# URL protocol setter cannot cross special and non-special
const u = new URL('http://a/'); u.protocol = 'custom'; const s = u.href; u.protocol = 'wss:rest'; return [s, u.href];
//# URL clearing search and hash removes the marker
const u = new URL('http://a/?q#h'); u.search = ''; u.hash = ''; const one = u.href; u.search = '?'; u.hash = '#'; return [one, u.href, u.search, u.hash];
//# URL href setter
const u = new URL('http://a/'); const e = await fail(() => { u.href = 'bad'; }); u.href = 'http://b/?z=1'; return [e, u.href, u.searchParams.get('z')];
//# URL origin and searchParams are read-only
const u = new URL('http://a/?x=1'); const p = u.searchParams; const s = await fail(() => { 'use strict'; u.origin = 'http://b'; }); return [s, u.origin, p === u.searchParams];
//# URL toString toJSON and coercion
const u = new URL('http://a/b'); return [String(u), u.toJSON(), JSON.stringify({ u }), u + '?', `${u}`];
//# URL searchParams follows search
const u = new URL('http://a/?x=1'); const p = u.searchParams; u.search = '?y=2&y=3'; const one = p.getAll('y'); u.href = 'http://b/?w=5'; return [one, p.get('w'), p.has('y')];
//# URL search follows searchParams
const u = new URL('http://a/?x=1#f'); u.searchParams.append('k', 'a b&c'); const one = u.href; u.searchParams.delete('x'); u.searchParams.delete('k'); return [one, u.href, u.search];
//# URL searchParams rewrites the query only on change
const u = new URL('http://a/?x=%7E+b'); const before = u.href; u.searchParams.get('x'); const mid = u.href; u.searchParams.sort(); return [before, mid, u.href];
//# URL file scheme
return ['file:///a/b', 'file:c:/x', 'file://host/p'].map(u => parts(new URL(u)));
//# URL methods reject other objects
const get = Object.getOwnPropertyDescriptor(URL.prototype, 'href').get; return [await fail(() => get.call({})), await fail(() => URL.prototype.toString.call({}))];
//# URLSearchParams from string
return [...new URLSearchParams('?a=1&b=%20x+y&a=&=z&c&&d=%zz')];
//# URLSearchParams strips only one question mark
return [...new URLSearchParams('??a=1')];
//# URLSearchParams from record and sequence
return [String(new URLSearchParams({ a: 1, b: null, c: 'x y' })), String(new URLSearchParams([['a', 1], ['a', 2]])), String(new URLSearchParams(new Map([['m', 'n']]))), String(new URLSearchParams(new URLSearchParams('q=1')))];
//# URLSearchParams from null and undefined
return [String(new URLSearchParams(null)), String(new URLSearchParams(undefined)), String(new URLSearchParams(5)), String(new URLSearchParams())];
//# URLSearchParams rejects bad sequences
return [await fail(() => new URLSearchParams([['a']])), await fail(() => new URLSearchParams([1])), await fail(() => new URLSearchParams([['a', 'b', 'c']])), await fail(() => new URLSearchParams([[Symbol('x'), 'b']]))];
//# URLSearchParams serializes like a form
return String(new URLSearchParams([['a b', "é~*-._!'()"], ['&=+%', '😀'], ['s', '\ud800']]));
//# URLSearchParams get has and size
const p = new URLSearchParams('a=1&a=2&b=3'); return [p.get('a'), p.get('z'), p.getAll('a'), p.getAll('z'), p.has('a'), p.has('a', '2'), p.has('a', '9'), p.has('a', undefined), p.size];
//# URLSearchParams set and delete
const p = new URLSearchParams('a=1&b=2&a=3&c=4'); p.set('a', 9); p.set('n', true); const one = String(p); p.append('b', 5); p.delete('b', '2'); const two = String(p); p.delete('b'); return [one, two, String(p)];
//# URLSearchParams sorts by UTF-16 units and stays stable
const p = new URLSearchParams([['z', 1], ['ﬃ', 2], ['🌈', 3], ['a', 2], ['z', 0], ['a', 1]]); p.sort(); return [...p];
//# URLSearchParams iteration sees changes
const p = new URLSearchParams('a=1&b=2&c=3'); const seen = []; for (const [k] of p) { seen.push(k); if (k === 'a') p.delete('b'); if (k === 'c' && p.size < 4) p.append('d', 4); } return seen;
//# URLSearchParams iterators
const p = new URLSearchParams('a=1&b=2'); return [[...p.keys()], [...p.values()], [...p.entries()], p.entries().next(), Object.prototype.toString.call(p.keys()), p[Symbol.iterator] === p.entries, typeof p.keys().map];
//# URLSearchParams forEach
const p = new URLSearchParams('a=1&b=2'); const out = []; p.forEach(function (v, k, o) { out.push(k, v, o === p, this.t); }, { t: 7 }); return [out, await fail(() => p.forEach(1))];
//# URLSearchParams needs its arguments
const p = new URLSearchParams(); return Promise.all([() => p.append('a'), () => p.get(), () => p.set('a'), () => p.has(), () => p.delete(), () => p.getAll()].map(fail));
