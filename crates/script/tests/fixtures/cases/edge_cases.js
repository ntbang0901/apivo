//// body_mode_mime
//: phase: "prerequest"
//: request: {"method":"POST","url":"__BASE__/x","body":{"mode":"raw","raw":"{}"}}
const { RequestBody } = require('postman-collection');
const b = new RequestBody({ mode: 'application/json', raw: '{"a":1}' });
console.log(b.mode, b.toString(), b.isEmpty(), b.toJSON());
pm.request.body = { mode: 'text', raw: 'abc' };

//// body_update_mime
//: phase: "prerequest"
//: request: {"method":"POST","url":"__BASE__/x","body":{"mode":"raw","raw":"{}"}}
pm.request.body.update({ mode: 'application/json', raw: '{"a":1}' });

//// body_urlencoded_string
//: phase: "prerequest"
//: replies: {"/f":{"status":200,"body":"ok"}}
await pm.sendRequest({ url: '__BASE__/f', method: 'POST', body: { mode: 'urlencoded', urlencoded: 'a=1&b=x y' } });
await pm.sendRequest({ url: '__BASE__/f', method: 'post', body: { mode: 'raw', raw: 12 } });
await pm.sendRequest({ url: '__BASE__/f', method: 'POST', body: { a: 1 } });
await pm.sendRequest({ url: '__BASE__/f', method: 'POST', body: JSON.stringify({ z: 'đ' }), headers: { 'X-Q': 1 } });

//// vendor_warnings_are_silent
const Ajv = require('ajv');
try { const v = new Ajv({ unknownFormats: 'ignore' }).compile({ properties: { a: { format: 'khong-co' } } }); console.log(v({ a: 'x' })); } catch (e) { console.log(e.message); }
const moment = require('moment'); console.log(moment('5 tháng 3').isValid()); moment().add('days', 1); moment.lang && moment.lang('en');

//// xml2json_odd_input
console.log(xml2Json(''));
console.log(xml2Json('   '));
console.log(xml2Json('không phải xml'));
console.log(xml2Json('{"a":1}'));
console.log(xml2Json('<a>'));
console.log(typeof xml2Json(undefined));

//// user_error_messages_kept
pm.test('a', () => { throw new Error('token is not initialized'); });
pm.test('b', () => { throw new TypeError("'x' is read-only"); });
pm.test('c', () => { throw new Error('not a function'); });
pm.test('d', () => { throw new Error("cannot read property 'a' of undefined"); });
throw new Error('config is not initialized');

//// frozen_and_const
'use strict';
const o = Object.freeze({ a: 1 });
pm.test('frozen', () => { o.a = 2; });
pm.test('add', () => { o.b = 2; });
pm.test('delete', () => { delete o.a; });
pm.test('const', () => { const c = 1; c = 2; });
pm.test('undeclared', () => { zzz = 1; });

//// getters_and_setters_env
//: environment: {"obj":"{\"a\":1}","num":"5","empty":"","bool":"true"}
//: globals: {"g":"gg","num":"9"}
//: variables: {"c":"cc","num":"8"}
//: data: {"d":"dd","num":"7"}
console.log(pm.variables.get('num'), pm.environment.get('num') + 1, pm.globals.get('num'), pm.collectionVariables.get('num'), pm.iterationData.get('num'), pm.variables.get('none'), pm.environment.has('empty'), pm.variables.has('c'));
pm.variables.set('num', 1); console.log(pm.variables.get('num'), pm.environment.get('num'));
console.log(pm.variables.replaceIn('{{num}}-{{g}}-{{none}}-{{empty}}|{{obj}}'), pm.environment.replaceIn('{{g}}'), pm.variables.toObject(), environment, globals);
console.log(environment['num'], globals.g, data.d, pm.environment.name, pm.iterationData.toObject());

//// chai_styles
pm.test('deep', () => pm.expect({ a: { b: [1, 2] } }).to.deep.equal({ a: { b: [1, 3] } }));
pm.test('eql', () => pm.expect([1, 2, 3]).to.eql([1, 2]));
pm.test('string', () => pm.expect('xin chào').to.include('tạm biệt'));
pm.test('match', () => pm.expect('abc').to.match(/^x/));
pm.test('oneOf', () => pm.expect(pm.response.code).to.be.oneOf([201, 202]));
pm.test('within', () => pm.expect(5).to.be.within(1, 3));
pm.test('above', () => pm.expect(5).to.be.above(10, 'quá nhỏ'));
pm.test('property', () => pm.expect({ a: 1 }).to.have.property('b'));
pm.test('nested', () => pm.expect({ a: { b: 1 } }).to.have.nested.property('a.b', 2));
pm.test('keys', () => pm.expect({ a: 1, b: 2 }).to.have.keys(['a']));
pm.test('length', () => pm.expect([1]).to.have.lengthOf(3));
pm.test('type', () => pm.expect('1').to.be.a('number'));
pm.test('null', () => pm.expect(undefined).to.not.be.undefined);
pm.test('exist', () => pm.expect(null).to.exist);
pm.test('empty', () => pm.expect([1]).to.be.empty);
pm.test('throw', () => pm.expect(() => { throw new Error('x'); }).to.not.throw());
pm.test('instance', () => pm.expect([]).to.be.an.instanceof(Map));
pm.test('members', () => pm.expect([1, 2]).to.have.members([2, 3]));
pm.test('satisfy', () => pm.expect(1).to.satisfy((n) => n > 1));
pm.test('closeTo', () => pm.expect(1.5).to.be.closeTo(1, 0.1));
pm.test('fail', () => pm.expect.fail('tự báo hỏng'));
pm.test('long', () => pm.expect('x'.repeat(200)).to.equal('y'));
pm.test('big', () => pm.expect({ a: 'x'.repeat(100), b: [1, 2, 3, 4], c: { d: { e: 1 } } }).to.equal(null));
pm.test('typo', () => pm.expect(1).to.be.equall(1));
pm.test('chain typo', () => pm.expect(1).to.bee.ok);
pm.test('date', () => pm.expect(new Date(0)).to.eql(new Date(1)));
pm.test('nan', () => pm.expect(NaN).to.equal(NaN));
pm.test('map', () => pm.expect(new Map([[1, 2]])).to.eql(new Map([[1, 3]])));
pm.test('fn', () => pm.expect(function abc() {}).to.equal(1));

//// response_asserts
//: reply: {"status":404,"headers":[["Content-Type","application/json"],["X-A","1"]],"body":"{\"error\":{\"code\":\"E1\",\"msg\":\"không thấy\"}}"}
pm.test('200', () => pm.response.to.have.status(200));
pm.test('ok', () => pm.response.to.be.ok);
pm.test('success', () => pm.response.to.be.success);
pm.test('text', () => pm.response.to.have.status('Not Found'));
pm.test('body', () => pm.response.to.have.body('x'));
pm.test('json path', () => pm.response.to.have.jsonBody('error.code'));
pm.test('json path v', () => pm.response.to.have.jsonBody('error.code', 'E2'));
pm.test('header', () => pm.response.to.have.header('x-b'));
pm.test('header v', () => pm.response.to.have.header('X-A', '2'));
pm.test('notFound', () => pm.response.to.be.notFound);
pm.test('clientError', () => pm.response.to.be.clientError);
pm.test('expect code', () => pm.expect(pm.response.code).to.eql(200));
pm.test('expect res', () => pm.expect(pm.response).to.have.status(200));
pm.test('include', () => pm.expect(pm.response.text()).to.include('E9'));
pm.test('not error', () => pm.response.to.not.be.error);
pm.test('withBody', () => pm.response.to.be.withBody);

//// html_response_json
//: reply: {"status":502,"headers":[["Content-Type","text/html"]],"body":"<html>\r\n<head><title>502 Bad Gateway</title></head>\r\n</html>"}
pm.test('json', () => { pm.response.json(); });
pm.test('be json', () => { pm.response.to.be.json; });
const $ = cheerio.load(pm.response.text()); console.log($('title').text());
var jsonData = JSON.parse(responseBody);

//// empty_response_json
//: reply: {"status":204,"headers":[],"body":""}
console.log(pm.response.text() === '', responseBody === '', pm.response.responseSize, pm.response.size().body);
pm.test('rỗng', () => pm.expect(pm.response.text()).to.be.empty);
pm.response.json();

//// cookies_and_headers
//: reply: {"status":200,"headers":[["Set-Cookie","JSESSIONID=AB=C%20D; Path=/; HttpOnly"],["Set-Cookie","lang=vi; Max-Age=100"],["ETag","\"x\""]],"body":""}
console.log(pm.cookies.get('JSESSIONID'), pm.cookies.has('lang'), pm.cookies.toObject(), postman.getResponseCookie('lang').value, postman.getResponseHeader('etag'));
console.log(pm.response.headers.toObject(), pm.response.headers.map(h => h.key), pm.response.headers.has('ETAG'), pm.response.headers.get('nope'), pm.response.headers.count());
pm.response.headers.each(h => console.log(h.key + '=' + h.value));

//// tests_assigned_many_ways
//: reply: {"status":200,"headers":[["Content-Type","application/json"]],"body":"{\"a\":[1,2]}"}
var jsonData = JSON.parse(responseBody);
tests["Body matches string"] = responseBody.has("a");
tests["Response time"] = responseTime < 20000;
tests["Content-Type " + postman.getResponseHeader("Content-Type")] = postman.getResponseHeader("Content-Type");
tests[1] = jsonData.a.length == 2;
tests['null'] = null;

//// console_everything
console.log('a', 1, null, undefined, true, { a: 1 }, [1, [2]], () => 1, function x() {}, Symbol('s'), 10n, new Date(0), /x/g, new Error('e'), new Map([[1, { a: 2 }]]), new Set([1]), new Uint8Array([1, 2]), NaN, -0, Infinity);
console.info('i'); console.warn('w'); console.error('e'); console.debug('d');
console.log(); console.log('%s có %d', 'x', 5, { z: 1 }); console.log(Object.create({ p: 1 }), Object.create(null), new (class Foo { constructor() { this.a = 1; } })());

//// console_members
console.log(['log', 'info', 'warn', 'error', 'debug', 'table', 'dir', 'time', 'timeEnd', 'trace', 'assert', 'group', 'groupEnd', 'count', 'clear'].map(k => k + ':' + typeof console[k]).join());

//// timers_order
setTimeout(() => console.log('t0'), 0); setImmediate(() => console.log('im')); Promise.resolve().then(() => console.log('p')); console.log('sync');
const h = setInterval(() => { console.log('i'); clearInterval(h); }, 5); console.log(typeof h, typeof setTimeout(() => {}, 1));
await new Promise(r => setTimeout(r, 20)); console.log('end');

//// return_and_blocks
if (pm.response.code === 200) { console.log('200'); return; }
console.log('không tới');

//// shared_function_in_global
//: globals: {"loadUtils":"function loadUtils() { let u = {}; u.hi = function hi(n) { return 'hi ' + n; }; return u; } loadUtils"}
const utils = eval(globals.loadUtils)(); console.log(utils.hi('x')); eval(pm.globals.get('loadUtils')); console.log(typeof loadUtils);

//// cookie_case
//: reply: {"status":200,"headers":[["Set-Cookie","SID=a; Path=/"],["Set-Cookie","sid=b; Path=/"],["Set-Cookie","Lang=vi"]],"body":""}
console.log(pm.cookies.get('sid'), pm.cookies.get('SID'), pm.cookies.has('LANG'), pm.cookies.toObject(), pm.cookies.one('lang') && pm.cookies.one('lang').name, postman.getResponseCookie('LANG') && 1, pm.cookies.count());

//// cookie_jar_case
//: reply: {"status":200,"headers":[["Set-Cookie","SID=a; Path=/"]],"body":""}
const jar = pm.cookies.jar();
console.log(await jar.get('__BASE__/x', 'SID'), await jar.get('__BASE__/x', 'sid'));
const all = await jar.getAll('__BASE__/x'); console.log(all.map(c => c.name), all.toObject());

//// send_request_vars_in_url
//: phase: "prerequest"
//: environment: {"base":"__BASE__"}
//: replies: {"/f":{"status":201,"body":"ok"}}
const url = pm.variables.replaceIn('{{base}}/f'); const r = await pm.sendRequest(url); console.log(r.code);
const r2 = await pm.sendRequest(pm.environment.get('base') + '/f?q=' + encodeURIComponent('a b&c')); console.log(r2.code);

//// send_request_auth
//: phase: "prerequest"
//: replies: {"/f":{"status":201,"body":"ok"}}
await pm.sendRequest({ url: '__BASE__/f', auth: { type: 'basic', basic: [{ key: 'username', value: 'u' }, { key: 'password', value: 'p' }] } });
await pm.sendRequest({ url: '__BASE__/f', auth: { type: 'bearer', bearer: { token: 'tk' } } });

//// uuid_and_guid
const uuid = require('uuid'); console.log(uuid.v4().length, uuid().length, typeof uuid.v1, /^[0-9a-f-]{36}$/.test(pm.variables.replaceIn('{{$guid}}')), /^\d{10}$/.test(pm.variables.replaceIn('{{$timestamp}}')));

//// cheerio_scrape
//: reply: {"status":200,"headers":[["Content-Type","text/html; charset=utf-8"]],"body":"<!doctype html><html><head><meta name=\"csrf-token\" content=\"tok&amp;1\"><title>Trang chủ</title></head><body><form><input type=hidden name=_token value='abc'><select><option value=1 selected>Một</option></select></form><table><tr><td>1</td><td>2</td></tr></table></body></html>"}
const $ = cheerio.load(responseBody); console.log($('meta[name="csrf-token"]').attr('content'), $('input[name=_token]').val(), $('select').val(), $('td').map((i, e) => $(e).text()).get(), $('title').text(), $('form').serializeArray ? $('form').serializeArray() : 0);
pm.environment.set('csrf', $('input[name="_token"]').val());

//// print_cheerio
const $ = cheerio.load('<ul><li>1</li><li>2</li></ul>'); console.log($('li').length); console.log(typeof $('li')[0], $('li')[0].name);

//// charset_latin1
//: reply: {"status":200,"headers":[["Content-Type","text/plain; charset=windows-1258"]],"bodyBase64":"4eI="}
console.log(pm.response.text());

//// charset_iso
//: reply: {"status":200,"headers":[["Content-Type","text/html; charset=ISO-8859-1"]],"bodyBase64":"6eg="}
console.log(pm.response.text(), responseBody);

//// charset_utf16
//: reply: {"status":200,"headers":[["Content-Type","application/json; charset=utf-16le"]],"bodyBase64":"ewAiAGEAIgA6ADEAfQA="}
console.log(pm.response.text(), pm.response.json());

//// bom_json
//: reply: {"status":200,"headers":[["Content-Type","application/json"]],"bodyBase64":"77u/eyJhIjoxfQ=="}
console.log(pm.response.json(), responseBody.length, responseBody.charCodeAt(0)); console.log(JSON.parse(responseBody));

//// big_numbers_json
//: reply: {"status":200,"headers":[["Content-Type","application/json"]],"body":"{\"id\":12345678901234567890,\"f\":1.10,\"e\":1e3,\"neg\":-0,\"dup\":1,\"dup\":2,\"__proto__\":{\"x\":1},\"\":0}"}
const j = pm.response.json(); console.log(j.id, j.f, j.e, j.neg, j.dup, j[''], j.x, Object.keys(j)); pm.environment.set('id', j.id); pm.environment.set('all', j);

//// jsonp
//: reply: {"status":200,"headers":[["Content-Type","application/javascript"]],"body":"cb({\"a\":1});"}
console.log(pm.response.json ? 1 : 0, JSON.parse(responseBody.replace(/^cb\(|\);?$/g, '')));

//// variable_types_roundtrip
pm.environment.set('n', 1.0); pm.environment.set('b', false); pm.environment.set('o', { a: [1] }); pm.environment.set('u', undefined); pm.environment.set('nul', null); pm.environment.set('d', new Date(0)); pm.environment.set('f', () => 1); pm.environment.set('s', new Set([1])); pm.environment.set('', 'rỗng'); pm.environment.set('tên biến', 'có dấu');
console.log(pm.environment.toObject(), pm.environment.get('o').a, typeof pm.environment.get('d'), pm.variables.get('tên biến'));

//// chained_env_functions
console.log(pm.environment.set('a', 1), pm.environment.unset('a'), pm.environment.unset('không có'), pm.environment.clear(), pm.environment.values ? pm.environment.values.count() : 0, pm.environment.id !== undefined);

//// info_and_location
console.log(pm.info.eventName, pm.info.iteration, pm.info.iterationCount, pm.info.requestName, pm.info.requestId, pm.execution.location.current, pm.execution.location, request.name, iteration);

//// reassign_response_globals
//: reply: {"status":200,"headers":[["Content-Type","application/json"]],"body":"{\"a\":1}"}
var responseBody = 'mới'; var data = 5; let request2 = request; const tests2 = tests; console.log(responseBody, data, typeof request2);
environment = { x: 1 }; console.log(environment, pm.environment.get('x'));

//// local_named_like_globals
let environment = 'dev'; const globals = 1; let _ = 'x'; const CryptoJS = 2; function postman() {} class tests {} console.log(environment, globals, _, CryptoJS, typeof postman, typeof tests);

//// set_next_request_many
postman.setNextRequest('a'); postman.setNextRequest("b"); pm.setNextRequest && pm.setNextRequest('c'); console.log(typeof pm.setNextRequest);

//// async_pm_test_done
pm.test('done ok', (done) => { setTimeout(() => { pm.expect(1).to.equal(1); done(); }, 5); });
pm.test('done lỗi', (done) => { setTimeout(() => { done(new Error('hỏng')); }, 5); });

//// tests_nested
pm.test('ngoài', () => { pm.test('trong', () => { pm.expect(1).to.equal(2); }); pm.expect(1).to.equal(1); });

//// send_request_in_test
//: replies: {"/f":{"status":201,"body":"{\"a\":1}","headers":[["Content-Type","application/json"]]}}
pm.test('gọi API', (done) => { pm.sendRequest('__BASE__/f', (e, r) => { try { pm.expect(r).to.have.status(200); done(); } catch (x) { done(x); } }); });
pm.sendRequest('__BASE__/f', (e, r) => { pm.test('muộn', () => { pm.expect(r.json().a).to.equal(2); }); });

//// label_and_misc_syntax
outer: for (let i = 0; i < 3; i++) { for (let j = 0; j < 3; j++) { if (j == 1) continue outer; if (i == 2) break outer; console.log(i, j); } }
const { a = 1, ...rest } = { b: 2, c: 3 }; console.log(a, rest, a ?? 2, rest?.x?.y, 2 ** 3, 1_000, `${a}\n2`); class P { #x = 1; static s = 2; get x() { return this.#x; } } console.log(new P().x, P.s);
console.log([1, [2, [3]]].flat(Infinity), Object.fromEntries([['a', 1]]), 'aXbX'.replaceAll('X', '-'), [1, 2, 3].at(-1), [3, 1].toSorted ? 1 : 0, Object.groupBy ? 1 : 0, 'abc'.match(/(?<l>b)/).groups.l, 'a1b2'.matchAll ? [...'a1b2'.matchAll(/\d/g)].length : 0);
var x = 08; console.log(010, x); with ({ q: 1 }) { console.log(q); }

//// generator_iterators
function* g() { yield 1; yield* [2, 3]; } console.log([...g()]); (async () => { for await (const x of (async function* () { yield 'a'; })()) console.log(x); })();

//// regex_unicode
console.log('Nguyễn Văn Ạ'.match(/\p{Lu}/gu), 'a\u0301'.normalize('NFC').length, 'ĐÀ NẴNG'.toLowerCase(), 'straße'.toUpperCase(), 'İ'.toLowerCase().length, /(?<=\$)\d+/.exec('giá $42')[0], 'x'.padStart(3, 'ab'), 'đường phố'.normalize('NFD').replace(/[\u0300-\u036f]/g, ''));

//// xml_cases
const show = (t) => { try { console.log(t, xml2Json(t)); } catch (e) { console.log(t, 'lỗi', e.name, e.message); } };
['<a/>junk', '<a>', '', '   ', 'abc', '<a><b></a>', '<a/><b/>', '{"a":1}', '<a>1</a>', undefined, null, 5].forEach(show);

//// string_has
//: reply: {"status":200,"headers":[["Content-Type","text/plain"]],"body":"Xin chào (a+b) World"}
tests["Body matches string"] = responseBody.has("chào");
tests["không có"] = responseBody.has("world");
console.log(responseBody.has('(a+b)'), responseBody.has(/WORLD/i), responseBody.has(''), responseBody.has('.*'), 'a5'.has(5));
const names = []; for (const k in 'ab') names.push(k); console.log(names, Object.keys(String.prototype));

//// cookie_list
//: reply: {"status":200,"headers":[["Set-Cookie","SID=a; Path=/"],["Set-Cookie","Lang=vi"]],"body":""}
console.log(pm.response.cookies.toObject(), responseCookies, typeof responseCookies);

//// scope_empty
pm.environment.set('u', undefined); pm.environment.set('n', null); pm.environment.set('e', ''); pm.environment.set('z', 0);
console.log(pm.environment.toObject(), pm.variables.toObject(), Object.keys(pm.environment.toObject()));

//// body_modes
for (const body of [{ mode: 'application/json', raw: '{"a":1}' }, { mode: 'text', raw: 'x' }, { mode: 'RAW', raw: 'y' }, { raw: 'z' }, 'chuỗi']) {
  await new Promise((done) => pm.sendRequest({ url: 'http://127.0.0.1:4242/x', method: 'POST', header: { 'Content-Type': 'application/json' }, body }, done));
}

//// request_body_update
pm.request.body.update({ mode: 'application/json', raw: '{"b":2}' });
console.log(pm.request.body.mode, pm.request.body.raw, pm.request.body.isEmpty());

//// locale_numbers
const n = 1234567.8915;
console.log(n.toLocaleString(), (0).toLocaleString(), (-1234.5).toLocaleString(), (1e21).toLocaleString(), NaN.toLocaleString(), (Infinity).toLocaleString(), (999).toLocaleString(), (0.12345).toLocaleString());
console.log(n.toLocaleString('en-US', { minimumFractionDigits: 2, maximumFractionDigits: 2 }), n.toLocaleString('vi-VN'), n.toLocaleString('de-DE'), n.toLocaleString('en-US', { style: 'currency', currency: 'USD' }), n.toLocaleString('vi-VN', { style: 'currency', currency: 'VND' }));
console.log((0.256).toLocaleString('en-US', { style: 'percent' }), (5).toLocaleString('en-US', { minimumIntegerDigits: 2 }), n.toLocaleString('en-US', { useGrouping: false }), (12).toLocaleString(undefined, { minimumFractionDigits: 3 }), n.toLocaleString('en-US', { maximumFractionDigits: 0 }));
console.log((123456789n).toLocaleString(), [1234.5, 'a', null].toLocaleString());

//// locale_compare_many
console.log(['b', 'a', 'C', 'A', 'đ', 'd', 'é', 'e', 'z', 'ă', '1', '_', ' ', '10', '2', 'Z', 'ê', 'Đ'].sort((a, b) => a.localeCompare(b)));
console.log('a'.localeCompare('b'), 'a'.localeCompare('A'), 'a'.localeCompare('á'), 'a'.localeCompare('a'), 'résumé'.localeCompare('resume'), 'a'.localeCompare('B'), 'item 10'.localeCompare('item 2'));
console.log('a'.localeCompare('A', undefined, { sensitivity: 'base' }), 'a'.localeCompare('á', 'vi', { sensitivity: 'accent' }), 'item 10'.localeCompare('item 2', undefined, { numeric: true }), 'a'.localeCompare('á', 'en', { sensitivity: 'base' }));
console.log(['Nguyễn Văn B', 'nguyễn văn a', 'Trần', 'Đỗ', 'Dương', 'Ân', 'An'].sort((a, b) => a.localeCompare(b)));

//// json_crlf
//: reply: {"status":200,"headers":[["Content-Type","text/html"]],"body":"<html>\r\n<body>lỗi</body>\r\n</html>"}
try { pm.response.json(); } catch (e) { console.log(e.name, e.message); }

//// use_strict_top
'use strict';
total = 5; const f = Object.freeze({ a: 1 }); f.a = 2; console.log(total, f.a);

//// locale_dates
const d = new Date(2024, 0, 5, 15, 4, 9);
console.log(d.toLocaleDateString(), d.toLocaleTimeString(), d.toLocaleString());
console.log(d.toLocaleDateString('en-US'), d.toLocaleDateString('en-GB'), d.toLocaleDateString('vi-VN'), d.toLocaleString('vi-VN'), d.toLocaleString('en-GB'), d.toLocaleDateString('de-DE'), d.toLocaleString('en-CA'), d.toLocaleString('sv-SE'));
console.log(d.toLocaleDateString('en-US', { year: 'numeric', month: 'long', day: 'numeric' }), d.toLocaleDateString('en-US', { weekday: 'long' }), d.toLocaleDateString('en-US', { month: 'short', day: '2-digit', year: 'numeric' }), d.toLocaleDateString('en-US', { year: 'numeric', month: '2-digit', day: '2-digit' }));
console.log(d.toLocaleTimeString('en-US', { hour: '2-digit', minute: '2-digit' }), d.toLocaleTimeString('en-US', { hour12: false }), new Date(2024, 0, 5).toLocaleTimeString('en-US', { hour12: false }));
console.log(new Date(NaN).toLocaleDateString(), new Date(2024, 11, 25, 0, 0, 0).toLocaleString(), new Date(2024, 11, 25, 12, 0, 0).toLocaleTimeString());

//// locale_time_zones
const at = new Date(Date.UTC(2024, 6, 5, 20, 4, 9));
for (const timeZone of ['UTC', 'Asia/Ho_Chi_Minh', 'America/New_York', 'Europe/London', 'Asia/Kolkata']) console.log(timeZone, at.toLocaleString('en-US', { timeZone }), at.toLocaleDateString('en-GB', { timeZone }));
try { at.toLocaleString('en-US', { timeZone: 'Asia/Hà_Nội' }); } catch (e) { console.log(e.name, e.message); }

//// aggregate_error
await Promise.any([Promise.reject(new Error('1')), Promise.reject(new Error('2'))]);
