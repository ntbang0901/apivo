//// read
//: reply: {"status":200,"headers":[["Set-Cookie","sid=abc; Path=/; HttpOnly"],["Set-Cookie","two=2%20x; Expires=Wed, 01 Jan 2031 00:00:00 GMT"]],"body":"{}"}
console.log(pm.cookies.get('sid'));
console.log(pm.cookies.get('two'));
console.log(pm.cookies.has('sid'));
console.log(pm.cookies.has('zz'));
console.log(pm.cookies.get('zz'));
console.log(pm.cookies.toObject());
console.log(pm.cookies.count());
console.log(pm.cookies.toString());

//// list
//: reply: {"status":200,"headers":[["Set-Cookie","sid=abc; Path=/; HttpOnly"],["Set-Cookie","two=2%20x; Expires=Wed, 01 Jan 2031 00:00:00 GMT"]],"body":"{}"}
console.log(pm.cookies.one('sid'));
console.log(pm.cookies.all());
console.log(pm.cookies.map((c) => c.name));
console.log(pm.cookies.idx(1).value);
console.log(pm.cookies.toJSON());

//// empty
//: phase: "prerequest"
console.log(pm.cookies.count());
console.log(pm.cookies.get('a'));
console.log(pm.cookies.toObject());

//// jar_with_promises
//: reply: {"status":200,"headers":[["Set-Cookie","sid=abc; Path=/; HttpOnly"],["Set-Cookie","two=2%20x; Expires=Wed, 01 Jan 2031 00:00:00 GMT"]],"body":"{}"}
const jar = pm.cookies.jar();
const url = '__BASE__/x';
console.log(await jar.get(url, 'sid'), await jar.get(url, 'none'));
console.log(await jar.set(url, 'a', 'b'));
console.log((await jar.getAll(url)).map((c) => c.name));
console.log(await jar.unset(url, 'a'), await jar.get(url, 'a'));
console.log(await jar.clear(url), await jar.getAll(url));

//// jar_with_callbacks
//: reply: {"status":200,"headers":[["Set-Cookie","sid=abc; Path=/; HttpOnly"],["Set-Cookie","two=2%20x; Expires=Wed, 01 Jan 2031 00:00:00 GMT"]],"body":"{}"}
const jar = pm.cookies.jar();
const url = '__BASE__/x';
jar.get(url, 'sid', (e, v) => { console.log(e, v);
  jar.set(url, { name: 'n', value: 'v', httpOnly: true, path: '/x' }, (e2, c) => { console.log(e2, c);
    jar.getAll(url, (e3, all) => { console.log(e3, all.length);
      jar.unset(url, 'n', (e4, r) => { console.log(e4, r);
        jar.clear(url, (e5) => console.log(e5)); }); }); }); });

//// jar_set_text
//: reply: {"status":200,"headers":[["Set-Cookie","sid=abc; Path=/; HttpOnly"],["Set-Cookie","two=2%20x; Expires=Wed, 01 Jan 2031 00:00:00 GMT"]],"body":"{}"}
const jar = pm.cookies.jar();
console.log(await jar.set('__BASE__/x', 'raw=1; Path=/'));
console.log(await jar.set('__BASE__/x', 'k', 5));

//// jar_getall_without_http_only
//: reply: {"status":200,"headers":[["Set-Cookie","sid=abc; Path=/; HttpOnly"],["Set-Cookie","two=2%20x; Expires=Wed, 01 Jan 2031 00:00:00 GMT"]],"body":"{}"}
console.log((await pm.cookies.jar().getAll('__BASE__/x', { http: false })).map((c) => c.name));

//// jar_wrong_arguments
//: reply: {"status":200,"headers":[["Set-Cookie","sid=abc; Path=/; HttpOnly"],["Set-Cookie","two=2%20x; Expires=Wed, 01 Jan 2031 00:00:00 GMT"]],"body":"{}"}
const jar = pm.cookies.jar();
for (const call of [() => jar.get(), () => jar.get('__BASE__/x'), () => jar.set('__BASE__/x'), () => jar.getAll(), () => jar.unset('__BASE__/x'), () => jar.clear()]) {
  try { await call(); } catch (e) { console.log(e.name, e.message); }
}
