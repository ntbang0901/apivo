//// url
const sdk = require('postman-collection');
console.log(new sdk.Url('https://u:p@h.vn:8080/a/:id/b?x=1&y#f').toString());
console.log(new sdk.Url('http://h.vn/a?x=1').toJSON());
console.log(new sdk.Url({ protocol: 'https', host: ['a', 'vn'], path: ['x'], query: [{ key: 'q', value: '1' }] }).toString());
console.log(new sdk.Url('h.vn/a/:id').variables.count());
console.log(sdk.Url.parse('http://h/p?a=b').query);
console.log(new sdk.Url('h.vn/a b?c=d e').getQueryString());

//// header_list
const sdk = require('postman-collection');
const list = new sdk.HeaderList(null, [{ key: 'A', value: '1' }, { key: 'b', value: '2' }, { key: 'a', value: '3' }]);
console.log(list.get('A'));
console.log(list.has('B'));
console.log(list.count());
console.log(list.toObject());
console.log(list.toString());
console.log(sdk.Header.parse('K: v\nL: w'));
console.log(new sdk.Header('X: y').toJSON());
console.log(list.one('a').value);
console.log(list.contentSize());

//// property_list
//: why: "For an empty value such as 0 the reference returns the whole variable object instead of the value"
//: ours: {"console":[["log",[1,2]],["log",false],["log",5],["log",1],["log","a"],["log",7],["log",2],["log",["p","z","b"],{"p":"","z":0,"b":2}]]}
const sdk = require('postman-collection');
const list = new sdk.PropertyList(sdk.Variable, null, [{ key: 'a', value: 1 }, { key: 'b', value: 2 }]);
console.log(list.map((v) => v.value));
console.log(list.upsert({ key: 'a', value: 5 }));
console.log(list.get('a'));
console.log(list.filter((v) => v.value > 3).length);
console.log(list.idx(0).key);
console.log(list.reduce((s, v) => s + v.value, 0));
console.log(list.find((v) => v.key === 'b').value);
list.remove('a'); list.insert({ key: 'z', value: 0 }, 'b'); list.prepend({ key: 'p' }); console.log(list.map((v) => v.key), list.toObject());

//// variable_scope
const sdk = require('postman-collection');
const s = new sdk.VariableScope({ values: [{ key: 'a', value: '1' }, { key: 'n', value: '5', type: 'number' }] });
s.set('b', 'x{{a}}');
console.log(s.get('a'));
console.log(s.get('n'));
console.log(s.has('zz'));
console.log(s.toObject());
console.log(s.replaceIn('{{b}}-{{none}}'));
console.log(s.replaceIn({ q: ['{{a}}'] }));

//// variable_types
const sdk = require('postman-collection');
console.log(new sdk.Variable({ key: 'k', value: '12', type: 'number' }).get());
console.log(new sdk.Variable({ key: 'k', value: 'false', type: 'boolean' }).get());
console.log(new sdk.Variable({ key: 'k', value: 12, type: 'string' }).get());
console.log(new sdk.Variable({ key: 'k', value: 'v' }).toJSON());

//// request
const sdk = require('postman-collection');
const r = new sdk.Request({ url: 'http://h.vn/a?x=1', method: 'post', header: [{ key: 'A', value: '1' }], body: { mode: 'raw', raw: 'hi' } });
console.log(r.method);
console.log(r.url.toString());
console.log(r.headers.get('a'));
console.log(r.body.toString());
console.log(r.toJSON());
console.log(r.getHeaders());
r.upsertHeader({ key: 'a', value: '2' }); r.addHeader({ key: 'C', value: '3' }); r.removeHeader('a'); r.addQueryParams('y=2'); r.removeQueryParams('x'); console.log(r.getHeaders(), r.url.toString());

//// response
const sdk = require('postman-collection');
const r = new sdk.Response({ code: 201, body: '{"a":1}', header: [{ key: 'Content-Type', value: 'application/json' }], responseTime: 5 });
console.log(r.code);
console.log(r.reason());
console.log(r.json());
console.log(r.text());
console.log(r.headers.get('content-type'));
console.log(r.size());
console.log(r.responseTime);

//// request_body
const sdk = require('postman-collection');
console.log(new sdk.RequestBody({ mode: 'urlencoded', urlencoded: 'a=1&b=2' }).toString());
console.log(new sdk.RequestBody({ mode: 'raw', raw: 'x' }).isEmpty());
console.log(new sdk.RequestBody({ mode: 'raw', raw: '' }).isEmpty());
console.log(new sdk.RequestBody({ mode: 'formdata', formdata: [{ key: 'a', value: 'b' }] }).toJSON());

//// query_param
const sdk = require('postman-collection');
console.log(sdk.QueryParam.parse('a=1&b&c='));
console.log(sdk.QueryParam.unparse([{ key: 'a', value: '1 2' }, { key: 'b', value: null }]));
console.log(new sdk.QueryParam('k=v').toString());

//// collection
const sdk = require('postman-collection');
const c = new sdk.Collection({ info: { name: 'N' }, variable: [{ key: 'v', value: '1' }], item: [{ id: 'f', name: 'folder', item: [{ id: 'x', name: 'one', request: 'http://a/1', event: [{ listen: 'test', script: { exec: ['a', 'b'] } }] }] }, { id: 'y', name: 'two', request: 'http://a/2' }] });
c.forEachItem((i) => console.log(i.name, i.request.url.toString(), i.events.count()));
c.forEachItemGroup((g) => console.log(g.name));
console.log(c.name);
console.log(c.items.count());
console.log(c.items.idx(0).items.idx(0).events.idx(0).script.toSource());
console.log(c.variables.get('v'));
console.log(c.oneDeep('x').name);

//// cookie
const sdk = require('postman-collection');
console.log(new sdk.Cookie('a=b; Path=/x; Secure; HttpOnly').toString());
console.log(sdk.Cookie.parse('a=b; Domain=h.vn; Max-Age=5'));
console.log(new sdk.CookieList(null, [{ key: 'a', value: 'b' }]).count());

//// type_checks
const sdk = require('postman-collection');
console.log(sdk.Request.isRequest(pm.request));
console.log(sdk.Response.isResponse(pm.response));
console.log(sdk.Url.isUrl(pm.request.url));
console.log(sdk.PropertyList.isPropertyList(pm.request.headers));
console.log(pm.request instanceof sdk.Request);
console.log(sdk.Header.isHeader({}));

//// substitutions
const sdk = require('postman-collection');
console.log(sdk.Property.replaceSubstitutions('{{a}} {{b}}', { a: 1 }));
console.log(sdk.Property.replaceSubstitutionsIn({ k: ['{{a}}'] }, [{ a: 'v' }]));

//// names
const sdk = require('postman-collection');
console.log(['Collection', 'Item', 'ItemGroup', 'Request', 'Response', 'Url', 'Header', 'HeaderList', 'Variable', 'VariableList', 'VariableScope', 'PropertyList', 'Property', 'PropertyBase', 'QueryParam', 'RequestBody', 'RequestAuth', 'FormParam', 'Cookie', 'CookieList', 'Event', 'EventList', 'Script', 'Description', 'Version'].filter((n) => typeof sdk[n] !== 'function'));
