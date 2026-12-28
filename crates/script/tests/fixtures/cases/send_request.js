//// callback_gets_response_and_cookies
//: replies: {"/j":{"status":201,"headers":[["Content-Type","application/json"],["X-A","1"],["Set-Cookie","sid=abc; Path=/; HttpOnly"],["Set-Cookie","two=2"]],"body":"{\"a\":1}"},"/404":{"status":404,"body":"nope"}}
pm.sendRequest('__BASE__/j', (error, response, info) => {
  console.log(error, response.code, response.json(), response.headers.get('x-a'));
  console.log(info.cookies.count(), info.cookies.get('sid'), info.cookies.get('two'));
});
console.log('sync');

//// promise
//: replies: {"/j":{"status":201,"headers":[["Content-Type","application/json"],["X-A","1"],["Set-Cookie","sid=abc; Path=/; HttpOnly"],["Set-Cookie","two=2"]],"body":"{\"a\":1}"},"/404":{"status":404,"body":"nope"}}
const r = await pm.sendRequest('__BASE__/404');
console.log(r.code, r.text(), r.status, r.responseSize, typeof r.responseTime);

//// returns_pm_with_a_callback
//: replies: {"/j":{"status":201,"headers":[["Content-Type","application/json"],["X-A","1"],["Set-Cookie","sid=abc; Path=/; HttpOnly"],["Set-Cookie","two=2"]],"body":"{\"a\":1}"},"/404":{"status":404,"body":"nope"}}
console.log(pm.sendRequest('__BASE__/j', () => {}) === pm);

//// connection_error
try { await pm.sendRequest('http://127.0.0.1:1/'); } catch (e) { console.log(e.name, e.message, e.code); }
pm.sendRequest('http://127.0.0.1:1/', (e, r) => console.log(e.message, r));

//// object_with_raw_json
//: replies: {"/j":{"status":201,"headers":[["Content-Type","application/json"],["X-A","1"],["Set-Cookie","sid=abc; Path=/; HttpOnly"],["Set-Cookie","two=2"]],"body":"{\"a\":1}"},"/404":{"status":404,"body":"nope"}}
pm.sendRequest({ url: '__BASE__/j', method: 'POST', header: { 'Content-Type': 'application/json', 'X-B': '2' }, body: { mode: 'raw', raw: JSON.stringify({ q: 1 }) } }, (e, r) => console.log(e, r.code));

//// object_with_header_list
//: replies: {"/j":{"status":201,"headers":[["Content-Type","application/json"],["X-A","1"],["Set-Cookie","sid=abc; Path=/; HttpOnly"],["Set-Cookie","two=2"]],"body":"{\"a\":1}"},"/404":{"status":404,"body":"nope"}}
await pm.sendRequest({ url: '__BASE__/j', method: 'PUT', header: [{ key: 'A', value: 'b' }], body: { mode: 'urlencoded', urlencoded: [{ key: 'x', value: '1 2' }] } });

//// object_with_header_text
//: replies: {"/j":{"status":201,"headers":[["Content-Type","application/json"],["X-A","1"],["Set-Cookie","sid=abc; Path=/; HttpOnly"],["Set-Cookie","two=2"]],"body":"{\"a\":1}"},"/404":{"status":404,"body":"nope"}}
await pm.sendRequest({ url: '__BASE__/j', method: 'post', header: 'H1: v1\nH2: v2', body: 'plain' });

//// headers_key_is_not_a_request_field
//: replies: {"/j":{"status":201,"headers":[["Content-Type","application/json"],["X-A","1"],["Set-Cookie","sid=abc; Path=/; HttpOnly"],["Set-Cookie","two=2"]],"body":"{\"a\":1}"},"/404":{"status":404,"body":"nope"}}
await pm.sendRequest({ url: '__BASE__/j', headers: { Z: '1' } });

//// object_with_formdata
//: replies: {"/j":{"status":201,"headers":[["Content-Type","application/json"],["X-A","1"],["Set-Cookie","sid=abc; Path=/; HttpOnly"],["Set-Cookie","two=2"]],"body":"{\"a\":1}"},"/404":{"status":404,"body":"nope"}}
await pm.sendRequest({ url: '__BASE__/j', method: 'POST', body: { mode: 'formdata', formdata: [{ key: 'f', value: 'v' }] } });

//// object_with_auth
//: replies: {"/j":{"status":201,"headers":[["Content-Type","application/json"],["X-A","1"],["Set-Cookie","sid=abc; Path=/; HttpOnly"],["Set-Cookie","two=2"]],"body":"{\"a\":1}"},"/404":{"status":404,"body":"nope"}}
await pm.sendRequest({ url: '__BASE__/j', auth: { type: 'basic', basic: [{ key: 'username', value: 'u' }, { key: 'password', value: 'p' }] } });

//// object_with_graphql
//: replies: {"/j":{"status":201,"headers":[["Content-Type","application/json"],["X-A","1"],["Set-Cookie","sid=abc; Path=/; HttpOnly"],["Set-Cookie","two=2"]],"body":"{\"a\":1}"},"/404":{"status":404,"body":"nope"}}
await pm.sendRequest({ url: '__BASE__/j', method: 'POST', body: { mode: 'graphql', graphql: { query: '{a}', variables: '{"b":1}' } } });

//// sdk_request
//: replies: {"/j":{"status":201,"headers":[["Content-Type","application/json"],["X-A","1"],["Set-Cookie","sid=abc; Path=/; HttpOnly"],["Set-Cookie","two=2"]],"body":"{\"a\":1}"},"/404":{"status":404,"body":"nope"}}
const { Request } = require('postman-collection');
await pm.sendRequest(new Request('__BASE__/j?z=1'));

//// variables_are_not_replaced
//: replies: {"/j":{"status":201,"headers":[["Content-Type","application/json"],["X-A","1"],["Set-Cookie","sid=abc; Path=/; HttpOnly"],["Set-Cookie","two=2"]],"body":"{\"a\":1}"},"/404":{"status":404,"body":"nope"}}
//: environment: {"v":"j"}
await pm.sendRequest('__BASE__/j?q={{v}}');
await pm.sendRequest(pm.environment.replaceIn('__BASE__/{{v}}'));

//// nothing_to_request
//: ours: {"sent":[]}
//: why: "The reference lets the sending layer report an empty URL; here it is reported at once without calling out"
try { await pm.sendRequest(); } catch (e) { console.log(e.message); }
try { await pm.sendRequest(''); } catch (e) { console.log(e.message); }
pm.sendRequest(null, (e, r) => console.log(e.message, r));
pm.sendRequest({}, (e, r) => console.log(e.message, r));

//// test_inside_callback
//: replies: {"/j":{"status":201,"headers":[["Content-Type","application/json"],["X-A","1"],["Set-Cookie","sid=abc; Path=/; HttpOnly"],["Set-Cookie","two=2"]],"body":"{\"a\":1}"},"/404":{"status":404,"body":"nope"}}
pm.sendRequest('__BASE__/j', (e, r) => { pm.test('in cb', () => { pm.expect(e).to.be.null; pm.expect(r).to.have.status(201); pm.expect(r).to.have.header('X-A'); pm.expect(r.json()).to.eql({ a: 2 }); }); });

//// several_at_once
//: replies: {"/j":{"status":201,"headers":[["Content-Type","application/json"],["X-A","1"],["Set-Cookie","sid=abc; Path=/; HttpOnly"],["Set-Cookie","two=2"]],"body":"{\"a\":1}"},"/404":{"status":404,"body":"nope"}}
const all = await Promise.all([pm.sendRequest('__BASE__/j'), pm.sendRequest('__BASE__/404')]);
console.log(all.map((r) => r.code));

//// nested_calls
//: replies: {"/j":{"status":201,"headers":[["Content-Type","application/json"],["X-A","1"],["Set-Cookie","sid=abc; Path=/; HttpOnly"],["Set-Cookie","two=2"]],"body":"{\"a\":1}"},"/404":{"status":404,"body":"nope"}}
pm.sendRequest('__BASE__/j', (e, r) => { pm.sendRequest('__BASE__/404', (e2, r2) => { pm.environment.set('last', r2.code); }); });

//// token_for_the_main_request
//: replies: {"/j":{"status":201,"headers":[["Content-Type","application/json"],["X-A","1"],["Set-Cookie","sid=abc; Path=/; HttpOnly"],["Set-Cookie","two=2"]],"body":"{\"a\":1}"},"/404":{"status":404,"body":"nope"}}
//: phase: "prerequest"
pm.sendRequest('__BASE__/j', (e, r) => { pm.environment.set('tok', r.json().a); pm.request.headers.upsert({ key: 'X-Token', value: String(r.json().a) }); });
